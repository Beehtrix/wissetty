<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" width="560" alt="Wissetty">
  </picture>
</h1>
<p align="center">An AI assistant for developers, DevOps, SysOps, SRE and everyone else who works in the terminal</p>

[![License](https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge)](LICENSE)
[![DCO](https://img.shields.io/badge/DCO-sign--off-blue?style=for-the-badge)](CONTRIBUTING.md)
[![Discord](https://img.shields.io/discord/1586359833467166761?style=for-the-badge&cacheSeconds=120&logo=discord)](https://discord.gg/2HmEMf9YKv)

## What Wissetty does

Wissetty is an AI agent that works in your terminal. Describe a task in plain language, and it reads your files, runs commands, changes code and explains what it did. You choose the AI model, and you can stay in the shell and the editor you already use.

```console
$ wissetty -p "Find out why nginx does not start and fix it"
$ git diff | wissetty -p "Review this change"
$ : run the tests again and explain the error
```

The last line works at your normal shell prompt after you set up the plugin for [ZSH](docs/zsh.md), [Bash](docs/bash.md) or [PowerShell](docs/powershell.md).

Use it to write software and scripts, set up systems and tools, debug problems, review changes and handle routine work in the shell. There are three ways to work with it:

| Mode | Start it with | Good for |
| --- | --- | --- |
| Interactive | `wissetty` | Longer tasks in one conversation |
| One-shot | `wissetty -p "…"` | Single questions, pipes and scripts |
| ZSH, Bash or PowerShell | `: your question` | Asking at your normal shell prompt |

## What sets it apart

- **AI at your normal shell prompt, in [ZSH](docs/zsh.md), [Bash](docs/bash.md) and, on Windows, [PowerShell](docs/powershell.md).** This changes how you work: you do not leave the shell. Type `:` and a question between two ordinary commands, and the agent answers or does the work right there. It knows your last commands and whether they failed, but not what they printed, so ask `: run that again and explain the error`. The conversation continues with every `:` line. Choose files with `@` and Tab, or, in ZSH and Bash, press Alt+: to send what you have already typed. You can also pipe output into Wissetty or call it from scripts.
- **A native program written in Rust.** Wissetty is a single file that starts in a fraction of a second. It runs without Node.js or Python, on your laptop as well as on a server you reach over SSH.
- **Your choice of model.** Anthropic, OpenAI, Google, GitHub Copilot, OpenRouter, Ollama and others: see the [list of more than 40 providers](docs/providers.md#supported-providers), or add your own compatible endpoint. You can change the model in the middle of a conversation.
- **Agents for different work.** `wissetty` does the work, `sage` researches without changing anything, and `muse` writes a plan. You can [define your own](docs/customization.md) with their own instructions, model and tools.
- **Work in parallel.** An agent can hand parts of a task to several other agents that run at the same time. Separate Git worktrees keep experiments away from your working copy.
- **Skills, commands and project instructions** are Markdown files that you can share in your repository. Skills for planning, pull request descriptions and writing your own agents are built in, and [wissetty-extras](https://github.com/aigentist/wissetty-extras) has more skills, agents and commands to copy.
- **[MCP servers](docs/mcp.md)** connect external tools.
- **Your data stays under your control.** No telemetry; conversations are stored on your computer, and prompts go directly to the provider you choose.

## Where it comes from

Wissetty is built on [ForgeCode](https://github.com/tailcallhq/forgecode), an open source coding agent that Tailcall started in December 2024 and that more than 70 people contributed to. ForgeCode is no longer actively developed: its last release, v2.14.0, came out on 1 October 2026.

Wissetty continues that work as an independent project. It keeps the agents, the ZSH integration and the full Git history, removes telemetry and the connection to ForgeCode's own servers, and adds native Bash support, fixes, current models and built-in skills. It is also meant for more than programming: setting up systems, finding faults and routine administration are part of the job.

## Coming from ForgeCode?

Wissetty reads your ForgeCode settings, can be installed next to `forge`, and copies your data with one command. See [what is different](docs/moving-from-forgecode.md#what-is-different-from-forgecode).

**Read [Moving from ForgeCode](docs/moving-from-forgecode.md) before you start it for the first time**, because until you copy the data both programs use the same directory.

## Install

Wissetty runs on:

| System | Processors |
| --- | --- |
| Linux | x86-64, ARM64 |
| macOS | Apple silicon, Intel |
| Windows 10 or newer | x86-64, ARM64 |

On Linux and macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/aigentist/wissetty/main/scripts/install.sh | sh
```

On Windows, or anywhere with Node.js:

```bash
npm install -g @wissetty/cli
```

[Getting started](docs/getting-started.md#install-wissetty) also covers Homebrew, Windows without npm, Android (Termux), building from source, updating and removal.

## Quickstart

Sign in to a provider, then start Wissetty in your project:

```bash
wissetty provider login
cd path/to/your/project
wissetty
```

Type a first question, for example `Explain how this project is organised`. Leave with `/exit`.

Or ask one question and return to the shell:

```bash
wissetty -p "Which parts of this project have no tests?"
```

To use the `:` prefix in ZSH with Oh My Zsh or in Bash 4.4 or newer on Linux, macOS or WSL, or in PowerShell 7.4 or newer on Windows, set it up and open a new terminal:

```bash
wissetty setup
```

```zsh
: run the last command again and explain the error
```

By default the agent changes files and runs commands **without asking first**. Read [Security and privacy](docs/security-and-privacy.md) before you use it on something important. [Providers and models](docs/providers.md) explains logins, local models and custom endpoints.

## Documentation

| I want to … | Page |
| --- | --- |
| install, update or remove Wissetty | [Getting started](docs/getting-started.md) |
| work with prompts, conversations, files and Git | [Usage](docs/usage.md) |
| use `:` in my shell | [ZSH integration](docs/zsh.md), [Bash integration](docs/bash.md), [PowerShell integration](docs/powershell.md) |
| choose a provider or model | [Providers and models](docs/providers.md) |
| change settings | [Configuration](docs/configuration.md) |
| write agents, skills, commands or `AGENTS.md` | [Customization](docs/customization.md) |
| connect external tools | [MCP servers](docs/mcp.md) |
| look up a command or use Wissetty in scripts | [Command-line reference](docs/cli.md) |
| know what is accessed, sent and stored | [Security and privacy](docs/security-and-privacy.md) |
| solve a problem | [Troubleshooting](docs/troubleshooting.md) |
| switch from ForgeCode | [Moving from ForgeCode](docs/moving-from-forgecode.md) |

## Community and contributing

Ask questions on [Discord](https://discord.gg/2HmEMf9YKv). Report bugs and suggest features in [GitHub issues](https://github.com/aigentist/wissetty/issues).

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you send a change. Report vulnerabilities as described in [SECURITY.md](SECURITY.md), not in a public issue. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## License and attribution

Licensed under the [Apache License 2.0](LICENSE). Original work Copyright 2025 Tailcall. See [NOTICE](NOTICE) for attribution.

The code comes from [ForgeCode](https://github.com/tailcallhq/forgecode) by the tailcallhq contributors, whose commits are kept in the git history. ForgeCode is mentioned only to describe that origin; the original authors do not endorse or support Wissetty.
