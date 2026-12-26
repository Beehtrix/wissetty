---
name: create-plan
description: Create an implementation plan as a Markdown file in plans/, with an objective, status, checkbox tasks, verification criteria and risks, and check its structure with the included script. Use when the user asks for a plan, roadmap or strategy, or when a complex change should be broken into steps before any code is written. Only plans the work; the execute-plan skill carries it out.
---

# Create Plan

Write the smallest plan that reaches the goal and that another person or agent can carry out without this conversation. Do not change any code.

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

[The goal, who benefits and the expected result]

## Out of Scope

- [What this plan leaves out and why]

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

`Out of Scope`, `Decisions` and `Alternative Approaches` are optional. Leave them out when there is nothing to say.

Rules for the content:

- Every list item at the top level of `Implementation Plan` is a task and starts with `- [ ]`. Details go in indented items below it.
- Describe each task so that it can be done on its own: what, why, which files (`path/to/file:line`) and which tasks it depends on.
- Describe changes in words. The plan has no code blocks.
- Replace every placeholder in square brackets.
- Verification criteria are results that can be observed, not "works correctly".
- Open the code or document behind every claim about it. Do not cite from memory.

Keep it small:

- Every task serves the objective or a rule of the project. Delete a task that serves neither; do not justify it.
- Every task that changes behaviour names the test or check that proves it.
- Prefer the existing mechanism to a new one. A new abstraction, setting, state or background process needs a reason from the objective.
- Write a rare case down as a known limit in one line, under `Out of Scope` or the risks. Do not design a mechanism for it.
- For a risk, say what can be cut or shipped later. Never cut a check to save time.
- Aim for at most 10 tasks and 1200 words. A longer plan is usually two plans: split it, or tell the user why it cannot be split.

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

## 4. Review, when it is asked for

A plan needs a review only when the user or the project asks for one. The reviewer starts without this conversation, gets the plan and the original request, and does not edit the plan. Give the reviewer these rules:

- Check in the code or document that every cited file and fact says what the plan claims.
- A finding is **blocking** only when the plan cannot be carried out as written, misses something that was asked for, breaks a realistic use that works today, or causes a security problem or data loss. Everything else is a remark.
- Name what can be removed. A part that the objective does not need is a finding; "could be simpler" is not.
- Give the place that proves each finding and the smallest change that fixes it. What is out of scope is not a defect.

Then, as the author:

- Check each finding before you accept it. Reject a wrong one with a reason.
- Fix by correcting or removing text first. Add a task or a mechanism only when a blocking finding cannot be fixed in another way.
- Answer a remark with a small correction, one line as a known limit, or nothing.
- If the plan grows from round to round, stop fixing single findings and simplify the approach that causes them.
- Stop when no blocking finding is left. After three rounds with blocking findings, stop as well and let the user decide: show what is left and what could be cut. Never ask the reviewer for an approval.

## 5. Report

Give the user the path of the plan, the main decisions and the open questions. Do not start the work. When the user wants to go on, use the `execute-plan` skill.
