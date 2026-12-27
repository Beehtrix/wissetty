---
name: create-command
description: Create or change a custom Wissetty command, a Markdown file with a saved prompt that the user calls by name. Use when the user wants a new slash command, wants to save a prompt they repeat or asks how command files work.
---

# Create Command

A command is a saved prompt. The front matter holds its name and description, the text below it is sent to the agent when the user calls the command.

Use a command for a task that the user starts by name. If the agent should recognise by itself when a guide is useful, or if the task needs scripts or other files, create a skill instead.

## 1. Choose the place

- For this project: `<cwd>/.wissetty/commands/<name>.md`, where `<cwd>` is the directory in which Wissetty was started
- For all projects of the user: `{{global_commands_path}}/<name>.md`

Use the project directory unless the user wants the command everywhere. Files in `<cwd>/.forge/commands` are still read, but do not create new ones there. If a name exists more than once, the project wins over the user's directory, and both win over the built-in commands. Look at the existing commands first, so that you do not replace one by accident.

## 2. Write the file

```markdown
---
name: check
description: Check whether the code is ready to be committed
---
Check whether the changes in the working tree are ready to be committed:

1. Run the formatter, the linter and the tests of this project.
2. Fix every problem they report and run them again.
3. Look through the diff for leftovers such as debug output.

Report what you fixed and what is still open. Do not commit anything.
```

- Always give both `name` and `description`. The name comes from the front matter, not from the file name.
- Use lowercase letters, digits and hyphens in the name, starting with a verb if possible, and the same name for the file.
- Write a complete prompt that works without further input. Text that the user types after the name is added to the end of the prompt. Write `{{parameters}}` where it should go instead.
- Name the exact commands to run when the project has them.
- Say what the result should be and what the agent must not do.

## 3. Check

Run `wissetty cmd list --custom` if you can run commands. The new command must be in the list. If the file is invalid, a warning names it and the reason, and the command is missing from the list. Correct the error at once: an invalid file also hides a command with lower precedence, even a built-in one, whose name equals the file name.

Tell the user where the file is and how to call the command after starting Wissetty again: `/<name>` in the interactive mode, `:<name>` in ZSH, Bash or PowerShell, or `wissetty cmd execute <name>` in a shell.
