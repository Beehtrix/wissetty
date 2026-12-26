# Customization

You can give Wissetty instructions for your project, define your own agents, and save tasks you repeat as skills or commands. All of these are Markdown files, so you can keep them in your repository and share them with your team.

## Choose an agent

| Agent | Use it to | Changes files | Tools |
| --- | --- | --- | --- |
| `wissetty` (default) | Do the work | yes | Search, read, write, patch, undo, delete, shell, web pages, skills, task list, sub-agents, MCP |
| `sage` | Research and explain a codebase | no | Search, read, web pages |
| `muse` | Plan before you change anything | only plans in `plans/` | Search, read, web pages, `sage`, MCP |

Start with an agent, or switch during a session:

```bash
wissetty --agent sage        # when starting
wissetty agent list          # all agents, including your own
wissetty list tool sage      # tools of one agent
```

In the interactive mode use `/agent`, `/sage` or `/muse`; in ZSH use `:agent`, `:sage` or `:muse`.

The `wissetty` agent can hand parts of a task to other agents. Set `subagents = false` in the [configuration](configuration.md#agent-behaviour) to prevent this.

## Write `AGENTS.md` instructions

`AGENTS.md` holds instructions that every agent receives with each conversation. Use it for things the agent cannot guess from the code:

```markdown
# Project instructions

- Run `make test` before you say that a change is finished.
- Do not edit files in `generated/`.
- Write commit messages in the Conventional Commits style.
```

Wissetty reads up to three files and uses all of them:

1. `AGENTS.md` in the data directory, for all your projects
2. `AGENTS.md` in the root of the Git repository
3. `AGENTS.md` in the current directory

Keep the files short: their text is part of every request.

## Define an agent

Create a Markdown file in `.wissetty/agents/` in your project, or in `agents/` in the data directory for all projects. The text after the front matter is the system prompt.

`.wissetty/agents/reviewer.md`:

```markdown
---
id: reviewer
title: Review changes
description: Reviews code changes and reports problems without editing files
tools:
  - search
  - read
reasoning:
  enabled: true
user_prompt: |-
  <{{event.name}}>{{event.value}}</{{event.name}}>
  <system_date>{{current_date}}</system_date>
---
You review code changes. Report problems by severity, with file and line.
Do not suggest changes of style only.
```

Use it with `wissetty --agent reviewer`, `/agent` or `:reviewer`.

| Field | Meaning |
| --- | --- |
| `id` | Name of the agent, required. The ID of a built-in agent replaces that agent. |
| `title`, `description` | Shown in lists. Other agents read the description to decide when to delegate. |
| `tools` | Tools the agent may use. Without this field it has none. |
| `provider`, `model` | Provider ID and model, if they differ from the default |
| `user_prompt` | Template for your prompts. Keep the first line of the example, because [custom commands](#create-and-run-a-custom-command) need it. |
| `custom_rules` | Additional rules for the system prompt |
| `reasoning` | `enabled`, `effort`, `max_tokens`, `exclude` |
| `temperature`, `top_p`, `top_k`, `max_tokens` | Settings for the model |
| `max_turns`, `max_requests_per_turn`, `max_tool_failure_per_turn` | Limits |
| `compact` | [Compaction settings](configuration.md#compact-shorten-long-conversations) for this agent |
| `tool_supported` | `false` for models without tool calls |

Tool names: `search`, `read`, `write`, `patch`, `multi_patch`, `undo`, `remove`, `shell`, `fetch`, `skill`, `plan`, `todo_write`, `todo_read`, `task`, `mcp_*` for all MCP tools, and the ID of another agent to call that agent.

The prompts are [Handlebars](https://handlebarsjs.com/) templates. The [built-in agents](../crates/forge_repo/src/agents/) are good examples.

## Create a skill

A skill is a guide for one kind of task. The agent sees the names and descriptions of all skills and loads the full text only when a task needs it.

Create a directory with a `SKILL.md`, for example `.wissetty/skills/release-notes/SKILL.md`:

```markdown
---
name: release-notes
description: Write release notes from the commits since the last tag
---
1. Find the last tag with `git describe --tags --abbrev=0`.
2. Group the commits since that tag into features, fixes and other changes.
3. Write one sentence per change, for users and not for developers.
```

Other files in the directory, such as scripts or templates, are listed for the agent, and the text can refer to them.

Then ask for the task, or name the skill: `Use the release-notes skill`. `wissetty list skill` shows all skills. Three are built in: `create-skill` helps you write a new one, `execute-plan` carries out a plan from `plans/`, and `github-pr-description` writes a pull request description.

## Create and run a custom command

A command is a prompt you can call by name. Create a Markdown file in `.wissetty/commands/`, for example `.wissetty/commands/explain.md`:

```markdown
---
name: explain
description: Explain a file for a new team member
---
Explain {{parameters}} to someone who is new to this project.
Start with its purpose, then describe the main functions.
```

`{{parameters}}` is replaced by the text after the command. `name` and `description` are both required.

```bash
wissetty cmd list --custom
wissetty cmd execute explain src/main.rs
```

In the interactive mode type `/explain src/main.rs`, and in ZSH `:explain src/main.rs`.

If one agent or command file is invalid, none of that kind can be loaded. Check the last file you changed if you see an error about the front matter.

## Discovery and precedence

If the same name exists more than once, the entry closest to the top of this list is used:

| Agents and commands | Skills |
| --- | --- |
| `.wissetty/agents`, `.wissetty/commands` in the project | `.wissetty/skills` in the project |
| `.forge/agents`, `.forge/commands` in the project | `.forge/skills` in the project |
| `agents`, `commands` in the data directory | `~/.agents/skills` |
| built in | `skills` in the data directory |
| | built in |

"In the project" means the directory in which you start Wissetty. The data directory is usually `~/.wissetty`, see [Find your configuration](configuration.md#find-your-configuration).

Agents, skills, commands and `AGENTS.md` from a repository influence what the agent does on your machine. Read them before you start Wissetty in a project you do not trust.
