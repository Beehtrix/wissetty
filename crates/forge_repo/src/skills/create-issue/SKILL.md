---
name: create-issue
description: Write a GitHub issue for a bug or a feature request, using the issue templates of the repository, and create it with the GitHub CLI after the user agrees. Use when the user asks to report a bug, propose or request a feature, or write, draft or open an issue. Only writes the issue; it does not fix the bug or build the feature.
---

# Create Issue

Write a short issue that someone can act on without this conversation. Do not change the code of the project. Publish nothing before the user has seen the draft and agreed.

## 1. Learn the rules of the repository

- Find the repository with `gh repo view --json nameWithOwner,visibility,hasIssuesEnabled`. In a fork, ask whether the issue belongs to the fork or to the original project, and pass the answer with `--repo` to every later command.
- Read the templates in `.github/ISSUE_TEMPLATE/`, and `CONTRIBUTING.md` and `SECURITY.md` if they exist.
- Choose the template that fits: a bug is behaviour that differs from what is documented or clearly intended, a feature is behaviour that does not exist yet.
- List the labels with `gh label list --limit 200`. Use only labels that exist.

If `gh` is missing or not signed in, still write the draft, and tell the user what is needed to publish it.

## 2. Search for the same topic

Search open and closed issues with two or three different terms, for example the error message and the name of the command:

```bash
gh issue list --state all --limit 20 --search "<terms>"
```

- The same problem in an open issue: show it to the user and offer a comment there instead of a new issue.
- The same problem in a closed issue: check whether it came back, and link to it.
- A related issue: link to it.

## 3. Collect the facts

Ask the user only for what you cannot find out yourself and what the issue needs.

Never invent what the user experienced, tried or needs, even when a template asks for it in the first person. Use what the user said and what you checked. Describe the rest neutrally, such as "The list has no filter by date" instead of "I tried to filter it", or ask.

**Bug**

- Reproduce it with the smallest steps that show it. Use a temporary directory and test data. Do not run steps that can delete data, cost money or reach other people's systems; describe them instead.
- Note the exact command, the output, the version or commit and the operating system.
- Look for the cause in the code and cite it as `path/to/file:line`. Open each cited place; do not cite from memory.

**Feature**

- Describe the problem before the solution: who has it, and what they do today instead.
- Check in the code and documentation that the feature does not exist yet.
- Describe what the user will see. Add implementation details only when they limit the solution.
- Write acceptance criteria that can be checked, and say what is out of scope.
- If it contains several features that are useful on their own, propose several issues.

## 4. Check what may be public

**Possible vulnerability:** a bug that lets someone run commands, read or change data, get credentials or bypass a permission. When in doubt, treat it as one.

- Do not create a public issue, and do not put details into a comment, a branch name or a commit message.
- Tell the user why, and point to the private way in `SECURITY.md` or to **Security > Report a vulnerability** on GitHub. Offer to write the text for it.

**Private data:** remove API keys, tokens, names, email addresses, host names, private paths, prompts and code that is not public. Check logs and configuration line by line. Replace a value with a placeholder such as `<token>`.

## 5. Write the draft

- Follow the template. In a YAML form, every field with a `label` becomes a heading `### <label>` in the same order, and for a `dropdown` use one of its `options`. Leave out optional fields that have nothing to say. Tick a checkbox only when it is true; ask the user before you promise something in their name.
- Use the title prefix and the labels of the template. Add a severity or priority only when the repository has labels for it, with one sentence of reason in the draft.
- Without a template use these headings. Bug: `Description`, `Steps to reproduce`, `Expected behaviour`, `Actual behaviour`, `Environment`. Feature: `Problem`, `Proposed solution`, `Acceptance criteria`, `Out of scope`, `Alternatives`.
- The title names the visible problem or result, not the suspected cause.
- Separate what you observed from what you concluded. If something was only read in the code or not tested, say so under `Not verified`.
- Describe a proposed fix as a proposal.
- Write in the language of the existing issues.
- Keep it short: a bug usually needs less than 400 words, a feature less than 700. Remove repetition and everything that does not help to decide or to do the work.

## 6. Show it and publish it

Show the user the repository and whether it is public, the title, the labels, the complete text and similar issues. Ask whether to publish it. A request to "write" or "create" an issue is not yet this agreement, unless the user said that you should publish without asking. After changes to the content, show it again.

Write the text to a temporary file outside the project and pass the file, so the shell does not interpret the text:

```bash
gh issue create --repo "<owner/name>" --title "<title>" --label "<label>" --body-file "<file>"
```

Repeat `--label` for each label. Quote the title so that the shell does not expand `$`, backticks or quotation marks in it. If the command fails because of a label, create the issue without that label and say so. For any other error, check with `gh issue list` that the issue was not created before you try again.

Delete the temporary file. Give the user the link and say what was not verified. Do not start the fix or the feature unless the user asks for it.
