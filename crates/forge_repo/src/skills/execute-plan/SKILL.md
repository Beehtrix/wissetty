---
name: execute-plan
description: Execute structured task plans with status tracking. Use when the user provides a plan file such as `plans/2025-01-15-login-limit-v1.md` or asks you to carry out, continue or resume a plan.
---

# Execute Plan

Carry out a plan task by task and keep its file up to date, so that another person or agent can continue at any time.

## Task markers

```
- [ ]  not started
- [~]  in progress
- [x]  done
- [!]  failed or blocked
```

## Steps

1. **Read the whole plan**, including `Status`, `Decisions` and the verification criteria.
2. **Choose the task.** If a task is marked `[~]`, someone started it: check in the code what is already done and finish the rest. Otherwise take the first `[ ]` task whose dependencies are done.
3. **Mark it `[~]`** in the plan file before you start.
4. **Do the work** and check the result, for example with the tests that cover it.
5. **Update the plan file:**
   - Mark the task `[x]` only when it is complete and checked.
   - If it cannot be completed, mark it `[!]` and write the reason in an indented item below it.
   - Update `Status`: what is done, what is next, which questions are open.
   - Record a decision and its reason in `Decisions` when it is made. Add the section if it is missing.
6. **Repeat from step 2** while there is a task that can be done. After a failed task, go on only with tasks that do not depend on it.

Work in the existing file. Do not create a new version of the plan to record progress.

## When the plan does not fit

If the code differs from what the plan expects, change the affected tasks and record why in `Decisions`. Ask the user first when the change affects the objective or goes beyond what was asked for.

## The end

Read the plan file again.

- **Every task is `[x]`:** check the verification criteria, set `Status` to completed and report what was done. If a criterion is not met, say so and do not report completion.
- **Anything else:** the plan is not completed. Say so in `Status`, then report which tasks are open, what blocks them and what you need to continue.

Never report the plan as completed while a task has another marker.
