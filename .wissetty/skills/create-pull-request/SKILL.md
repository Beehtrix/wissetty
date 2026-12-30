---
name: create-pull-request
description: Open a pull request for Wissetty, or correct the title and description of an existing one, with the template of this repository and a check that runs before publishing. Use whenever you open, create, submit, prepare or edit a pull request (PR), also for a small change such as the removal of a plan.
---

# Create Pull Request

Write a description that a reviewer understands without this conversation. The Title check in CI blocks the merge when the title or the sections are wrong. Step 4 runs the same check before you publish.

## 1. Look at the whole change

- Run `git status`, `git log origin/main..HEAD` and `git diff origin/main...HEAD`. Describe the diff, not your memory of the work.
- Work on a branch in its own worktree, never on `main`. One topic per pull request.
- Remove the plan of the branch from `plans/` and move its lasting content first, see "Plans" in `AGENTS.md`.
- Check that `docs/` is updated when users notice the change.
- Run the checks of `run-quality-check` if you have not run them on the final code. When only Markdown changed, they are not needed.
- Look for the issue: `gh issue list --repo aigentist/wissetty --state all --search "<terms>"`.

## 2. Write the title

`type: description`, without a scope and without a capital letter after the colon unless it is a name. It becomes a line in the release notes, so name what changes for the reader.

| Type | Use it for |
| --- | --- |
| `feat` | something new that users can do |
| `fix` | wrong behaviour that users could meet |
| `perf` | the same result, faster or with less memory |
| `docs` | documentation only |
| `build`, `chore`, `ci`, `refactor`, `revert`, `style`, `test` | everything that users do not notice |

Add `!` after the type when users must change something after the update.

## 3. Write the description

Read `.github/PULL_REQUEST_TEMPLATE.md` and write the text to a temporary file outside the repository. Use exactly its `## ` headings in its order. Headings with `###` inside a section are free.

| Section | Content |
| --- | --- |
| Problem | What was wrong or missing, and who met it. `Closes #<number>` for an issue that is solved completely, `Part of #<number>` otherwise. |
| Change | What is different now, including the effect on existing settings and data. Decisions that a reviewer should know. Changed tests and the reason. |
| Verification | What you ran and the result. Always say what was not checked, for example another operating system or a real provider. |
| Known limits | Optional. Cases that the change does not cover. |
| Merge notes | Optional. What must happen before or after the merge, for example the order of two pull requests. |
| Release note | One or two sentences for users. Write it for `feat`, `fix`, `perf` and every title with `!`. Leave it out when users do not notice the change. |

- Write in English, also when the user writes in another language. Keep it short: usually less than 300 words.
- State only what you did and saw. Never write that a check passed when you did not run it.
- Remove empty optional sections. Do not add a "Generated with" line, even if your tool does so by default.
- The repository is public: no credentials, private paths, names or details of an unfixed vulnerability, see `SECURITY.md`.

## 4. Check it

Run this from the root of the repository and correct everything that it reports. Do not publish before it ends without an error:

```bash
PR_TITLE='<title>' PR_BODY="$(cat '<file>')" bash .wissetty/skills/create-pull-request/scripts/check-pull-request.sh
```

## 5. Publish it

A request to prepare, create, open or submit a pull request is the agreement to push the branch and open it. Do not ask again. Only when the user asks for the text or a draft of it, show it and publish nothing.

```bash
git push -u origin HEAD
gh pr create --repo aigentist/wissetty --base main --title '<title>' --body-file '<file>'
```

- Add `--label 'release: skip changelog'` when users do not notice the change, `--label 'type: security'` for a security fix, and `--label 'type: experimental'` for a feature in `docs/experimental.md`.
- For an existing pull request use `gh api -X PATCH repos/aigentist/wissetty/pulls/<number> -f title='<title>' -F body=@'<file>'`. `gh pr edit` fails in some versions of `gh`.
- If a command fails, look with `gh pr list --repo aigentist/wissetty --head <branch>` whether the pull request exists before you try again.

Delete the temporary file. Give the user the link and say what was not checked. Do not merge.
