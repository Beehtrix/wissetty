<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" width="560" alt="Wissetty">
  </picture>
</h1>
<p align="center">An AI assistant for developers, DevOps, SysOps, SRE and everyone else who works in the terminal</p>

<p align="center"><code>cargo install --locked --path crates/forge_main</code></p>

[![License](https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge)](LICENSE)
[![Discord](https://img.shields.io/discord/1586359833467166761?style=for-the-badge&cacheSeconds=120&logo=discord)](https://discord.gg/2HmEMf9YKv)

> **Wissetty is an independent continuation of [ForgeCode](https://github.com/tailcallhq/forgecode)**, based on the work of its original authors. See [About this fork](#about-this-fork).
>
> The command is `wissetty`. Existing ForgeCode settings keep working, see [Moving from ForgeCode](#moving-from-forgecode).

---

<details>
<summary><strong>Table&nbsp;of&nbsp;Contents</strong></summary>

- [About this fork](#about-this-fork)
- [Moving from ForgeCode](#moving-from-forgecode)
- [What's new](#whats-new)
- [Quickstart](#quickstart)
- [Usage Examples](#usage-examples)
- [Why Wissetty?](#why-wissetty)
- [How Wissetty Works: Three Modes](#how-wissetty-works-three-modes)
  - [Interactive Mode (TUI)](#interactive-mode-tui)
  - [One-Shot CLI Mode](#one-shot-cli-mode)
  - [ZSH Plugin Mode (`:` prefix)](#zsh-plugin-mode--prefix)
- [ZSH Plugin: The `:` Prefix System](#zsh-plugin-the--prefix-system)
  - [Agents](#agents)
  - [Sending Prompts](#sending-prompts)
  - [Attaching Files](#attaching-files)
  - [Conversation Management](#conversation-management)
  - [Git Integration](#git-integration)
  - [Shell Command Tools](#shell-command-tools)
  - [Session & Configuration](#session--configuration)
  - [Skills](#skills)
  - [Customizing Agent Behavior](#customizing-agent-behavior)
  - [Quick Reference: All `:` Commands](#quick-reference-all--commands)
- [Command-Line Options](#command-line-options)
- [Advanced Configuration](#advanced-configuration)
  - [Provider Configuration](#provider-configuration)
    - [Managing Provider Credentials](#managing-provider-credentials)
    - [Deprecated: Environment Variables](#deprecated-environment-variables)
  - [Configuration File](#configuration-file)
  - [Environment Variables](#environment-variables)
  - [MCP Configuration](#mcp-configuration)
  - [Example Use Cases](#example-use-cases)
  - [Usage in Multi-Agent Workflows](#usage-in-multi-agent-workflows)
- [Documentation](#documentation)
- [Installation](#installation)
- [Community](#community)
- [License](#license)

</details>

---

## About this fork

Wissetty continues ForgeCode as a separate project. The code comes from ForgeCode by the tailcallhq contributors, whose commits are kept in the git history. ForgeCode is mentioned only to describe that origin; the original authors do not endorse or support Wissetty.

## Moving from ForgeCode

Wissetty reads the settings of ForgeCode, so nothing has to be changed right away. To move an existing setup step by step, follow the [migration guide](docs/moving-from-forgecode.md). In short:

- **Global directory:** `~/.wissetty` is used when it exists. Otherwise Wissetty works directly in `~/.forge` (or `~/forge`), which it then shares with ForgeCode. To give it a directory of its own, run `wissetty config migrate`. This copies your settings, credentials, conversations, agents, skills and commands to `~/.wissetty` and leaves the old directory unchanged. Logs and caches are not copied.
- **Project directories:** `.forge/agents`, `.forge/skills` and `.forge/commands` are still loaded. When the same name exists in both places, `.wissetty/` wins.
- **Custom agents:** the built-in templates are now named `wissetty-*.md`. Agents that include them by their former `forge-*.md` names keep working.
- **Default agent:** it is now named `wissetty`. `:forge`, `--agent forge`, saved conversations and custom agents with `id: "forge"` keep working and refer to the same agent.
- **Environment variables:** `FORGE_*` names still work. A `WISSETTY_*` variable with the same ending takes precedence. The exception is `FORGE_BIN`, which is only used when it points to a `wissetty` binary.

## What's new

Compared with ForgeCode at commit `a22b49288`:

- **No telemetry.** Only local logs remain, kept for 7 days.
- **No Forge Services.** Provider API keys, workspace indexes and source code are no longer sent there. gRPC and semantic search are removed.
- **No automatic updates or extension installs.**
- **Local syntax checks** with Tree-sitter.
- **Exact patch matching** done locally. A patch that does not match exactly is rejected.
- **More reliable model lists.** One failing provider no longer blocks the others, and the list shows what a provider serves now.
- **New models:** GLM-5.4, GLM-5.3 and GLM-5.3 Flash for z.ai.

## Quickstart

To get started with Wissetty, build it from a checkout of this repository:

```bash
cargo install --locked --path crates/forge_main
```

On first run, Wissetty will guide you through setting up your AI provider credentials using the interactive login flow. Alternatively, you can configure providers beforehand:

```bash
# Configure your provider credentials interactively
wissetty provider login

# Then start Wissetty
wissetty
```
That's it! Wissetty is now ready to assist you with your development tasks.

## Usage Examples

Wissetty can be used in different ways depending on your needs. Here are some common usage patterns:

<details>
<summary><strong>Code Understanding</strong></summary>

```
> Can you explain how the authentication system works in this codebase?
```

Wissetty will analyze your project's structure, identify authentication-related files, and provide a detailed explanation of the authentication flow, including the relationships between different components.

</details>

<details>
<summary><strong>Implementing New Features</strong></summary>

```
> I need to add a dark mode toggle to our React application. How should I approach this?
```

Wissetty will suggest the best approach based on your current codebase, explain the steps needed, and even scaffold the necessary components and styles for you.

</details>

<details>
<summary><strong>Debugging Assistance</strong></summary>

```
> I'm getting this error: "TypeError: Cannot read property 'map' of undefined". What might be causing it?
```

Wissetty will analyze the error, suggest potential causes based on your code, and propose different solutions to fix the issue.

</details>

<details>
<summary><strong>Code Reviews</strong></summary>

```
> Please review the code in src/components/UserProfile.js and suggest improvements
```

Wissetty will analyze the code, identify potential issues, and suggest improvements for readability, performance, security, and maintainability.

</details>

<details>
<summary><strong>Learning New Technologies</strong></summary>

```
> I want to integrate GraphQL into this Express application. Can you explain how to get started?
```

Wissetty will provide a tailored tutorial on integrating GraphQL with Express, using your specific project structure as context.

</details>

<details>
<summary><strong>Database Schema Design</strong></summary>

```
> I need to design a database schema for a blog with users, posts, comments, and categories
```

Wissetty will suggest an appropriate schema design, including tables/collections, relationships, indexes, and constraints based on your project's existing database technology.

</details>

<details>
<summary><strong>Refactoring Legacy Code</strong></summary>

```
> Help me refactor this class-based component to use React Hooks
```

Wissetty can help modernize your codebase by walking you through refactoring steps and implementing them with your approval.

</details>

<details>
<summary><strong>Git Operations</strong></summary>

```
> I need to merge branch 'feature/user-profile' into main but there are conflicts
```

Wissetty can guide you through resolving git conflicts, explaining the differences and suggesting the best way to reconcile them.

</details>

## Why Wissetty?

Wissetty is for developers, DevOps engineers, system administrators, SREs and everyone else who works in a terminal. It brings an AI assistant into the environment you already work in and helps with everyday tasks:

- writing software and scripts
- configuring systems and tools
- debugging
- monitoring
- other routine work on the command line

What you get:

- **Zero configuration** - Just add your API key and you're ready to go
- **Seamless integration** - Works right in your terminal, where you already work
- **Multi-provider support** - Use OpenAI, Anthropic, or other LLM providers
- **Secure by design** - Restricted shell mode limits file system access and prevents unintended changes
- **Open-source** - Transparent, extensible, and community-driven

---

## How Wissetty Works: Three Modes

Wissetty has three distinct ways to use it. Understanding this distinction upfront will save you confusion.

### Interactive Mode (TUI)

Running `wissetty` with no arguments starts the interactive terminal UI, a persistent session where you type prompts and the AI responds in a conversational loop. This is the primary way to do multi-step work.

```bash
wissetty                              # Start a new interactive session
wissetty conversation resume <id>     # Resume a specific saved conversation in interactive mode
wissetty --conversation-id <id>       # Same: resume conversation by ID
wissetty --agent <agent-id>           # Start interactive session with a specific agent
wissetty -C /path/to/project          # Start in a specific directory
wissetty --sandbox experiment-name    # Create an isolated git worktree + branch, then start there
```

Once inside interactive mode, type your prompt and press Enter. Wissetty reads files, writes patches, runs commands, and maintains context across the whole session.

### One-Shot CLI Mode

Pass `-p` (or `--prompt`) to run a single prompt and exit. Wissetty does the work and returns to your shell. Useful for scripts, piping output, or quick tasks.

```bash
wissetty -p "Explain the purpose of src/main.rs"
wissetty -p "Add error handling to the parse() function in lib.rs"
echo "What does this do?" | wissetty    # Pipe input as the prompt
wissetty commit                         # Generate an AI commit message and commit (exits when done)
wissetty commit --preview               # Generate commit message, print it, then exit
wissetty suggest "find large log files" # Translate natural language to a shell command, then exit
```

> **Note:** `wissetty conversation resume <id>` opens the interactive TUI. It does **not** just print a message and exit. If you run it and see the cursor waiting, you are inside the interactive session. Type your prompt or press `Ctrl+C` to exit.

### ZSH Plugin Mode (`:` prefix)

Install the ZSH plugin once with `wissetty setup`, then use `:` commands directly at your shell prompt without ever typing `wissetty`. This is the fastest mode for day-to-day development: send prompts, switch conversations, commit, and suggest commands without leaving your shell.

```zsh
: refactor the auth module      # Send a prompt to the active agent
:commit                         # AI-powered git commit
:suggest "find large log files" # Translate description → shell command in your buffer
:conversation                   # Browse saved conversations with interactive picker
```

See the full [ZSH Plugin reference below](#zsh-plugin-the--prefix-system) for all commands and aliases.

---

## ZSH Plugin: The `:` Prefix System

When you install the ZSH plugin (`wissetty setup`), you get a `:` prefix command system at your shell prompt. This is the fastest way to use Wissetty during normal development; you never leave your shell.

**How it works:** Lines starting with `:` are intercepted before the shell sees them and routed to Wissetty. Everything else runs normally.

```zsh
: <prompt>         # Send a prompt to the active agent
:sage <prompt>     # Send a prompt to a specific agent by name (sage, muse, wissetty, or any custom agent)
:agent <name>      # Switch the active agent; opens interactive picker if no name given
```

### Agents

Wissetty ships with three built-in agents, each with a different role:

| Agent | Alias | Purpose | Modifies files? |
|---|---|---|---|
| `wissetty` | (default) | Implementation: builds features, fixes bugs, and runs tests | Yes |
| `sage` | `:ask` | Research: maps architecture, traces data flow, and reads code | No |
| `muse` | `:plan` | Planning: analyzes structure and writes implementation plans to `plans/` | No |

### Sending Prompts

```zsh
: refactor the auth module to use the new middleware
:sage how does the caching layer work?    # sage = read-only research agent
:muse design a deployment strategy        # muse = planning agent (writes to plans/)
:ask how does X work?                     # alias for :sage
:plan create a migration plan             # alias for :muse
```

The agent context persists. Typing `:sage` alone (no prompt text) switches the active agent to sage for all subsequent `: <prompt>` commands.

### Attaching Files

Type `@` in a prompt, then press Tab to fuzzy-search and select files. The path is inserted as `@[filename]` and attached as context to the AI.

```zsh
: review this code @[src/auth.rs] @[tests/auth_test.rs]
```

### Conversation Management

Wissetty saves every conversation. You can switch between them like switching directories.

```zsh
:new                      # Start a fresh conversation (saves current for :conversation -)
:new <initial prompt>     # Start a new conversation and immediately send a prompt
:conversation             # Open interactive picker: browse and switch conversations with preview
:conversation <id>        # Switch directly to a conversation by ID
:conversation -           # Toggle between current and previous conversation (like cd -)
:clone                    # Branch the current conversation (try a different direction)
:clone <id>               # Clone a specific conversation by ID
:rename <name>            # Rename the current conversation
:conversation-rename      # Rename a conversation via interactive picker
:retry                    # Retry the last prompt (useful if the AI misunderstood)
:copy                     # Copy the last AI response to clipboard as markdown
:dump                     # Export conversation as JSON
:dump html                # Export conversation as formatted HTML
:compact                  # Manually compact context to free up token budget
```

### Git Integration

```zsh
:commit                   # AI reads your diff, writes a commit message, and commits immediately
:commit <context>         # Same, but pass extra context: :commit fix typo in readme
:commit-preview           # AI generates the message and puts "git commit -m '...'" in your buffer
                          # so you can review/edit the message before pressing Enter
```

### Shell Command Tools

```zsh
:suggest <description>    # Translate natural language to a shell command and put it in your buffer
:edit                     # Open $EDITOR to compose a complex multi-line prompt, then send it
```

### Session & Configuration

Some commands change settings for the current session only. Others persist to your config file (`~/.wissetty/.wissetty.toml`). The distinction matters:

```zsh
# Session-only (reset when you close the terminal; not saved to config)
:model <model-id>              # Change model for this session only
:reasoning-effort <level>      # Set reasoning effort: none/minimal/low/medium/high/xhigh/max
:agent <id>                    # Switch active agent for this session

# Persistent (saved to config file)
:config-model <model-id>       # Set default model globally  (alias: :cm)
:config-provider               # Switch provider globally    (alias: :provider, :p)
:config-reasoning-effort <lvl> # Set default reasoning effort globally (alias: :cre)
:config-commit-model <id>      # Set model used for :commit  (alias: :ccm)
:config-suggest-model <id>     # Set model used for :suggest (alias: :csm)
:config-reload                 # Reset session overrides back to global config (alias: :cr)

# View & edit config
:info                          # Show current session info (model, agent, conversation ID)
:config                        # Display effective resolved configuration in TOML format
:config-edit                   # Open config file in $EDITOR (alias: :ce)
:tools                         # List available tools for the current agent
:skill                         # List available skills
```

### Skills

Skills are reusable workflows the AI can invoke as tools. Wissetty ships three built-in skills:

- **`create-skill`**: scaffold a new custom skill
- **`execute-plan`**: execute a plan file from `plans/`
- **`github-pr-description`**: generate a PR description from your diff

Use `:skill` to list available skills. The AI invokes them automatically when relevant, or you can ask explicitly: `: generate a PR description using the github-pr-description skill`.

**Custom skills** live in `SKILL.md` files with YAML front-matter. Precedence (highest first):

| Location | Path | Scope |
|---|---|---|
| Project-local | `.wissetty/skills/<name>/SKILL.md` | This project only |
| Global | `~/.wissetty/skills/<name>/SKILL.md` | All projects |
| Built-in | Embedded in binary | Always available |

Project-local skills override global ones, which override built-in ones. To scaffold a new skill, ask: `: create a new skill`.

### Customizing Agent Behavior

**`AGENTS.md`:** Create this file in your project root (or `~/.wissetty/AGENTS.md` globally) to give all agents persistent instructions such as coding conventions, commit message style, and things to avoid. Wissetty reads it automatically at the start of every conversation.

**Custom agents:** Place a `.md` file with YAML front-matter in `.wissetty/agents/` (project) or `~/.wissetty/agents/` (global) to define additional agents with their own models, tools, and system prompts. Project-local agents override global ones. The built-in agent files in `crates/forge_repo/src/agents/` are good examples of the format.

**Custom commands:** Place a `.md` file in `.wissetty/commands/` (project) or `~/.wissetty/commands/` (global) to define a shortcut command available via `:commandname`. The front-matter holds the `name` and `description`, and the text below it is the prompt:

```markdown
---
name: refactor
description: Refactor selected code
---

Please refactor this code to improve readability and performance.
```

Project-local commands override global ones.

### Quick Reference: All `:` Commands


| Command | Alias | What it does |
|---|---|---|
| `: <prompt>` | | Send prompt to active agent |
| `:new` | `:n` | Start new conversation |
| `:conversation` | `:c` | Browse/switch conversations (interactive picker) |
| `:conversation -` | | Toggle to previous conversation |
| `:clone` | | Branch current conversation |
| `:rename <name>` | `:rn` | Rename current conversation |
| `:conversation-rename` | | Rename conversation (interactive picker) |
| `:retry` | `:r` | Retry last prompt |
| `:copy` | | Copy last response to clipboard |
| `:dump` | `:d` | Export conversation as JSON |
| `:compact` | | Compact context |
| `:commit` | | AI commit (immediate) |
| `:commit-preview` | | AI commit (review first) |
| `:suggest <desc>` | `:s` | Translate natural language to command |
| `:edit` | `:ed` | Compose prompt in $EDITOR |
| `:sage <prompt>` | `:ask` | Q&A / code understanding agent |
| `:muse <prompt>` | `:plan` | Planning agent |
| `:agent <name>` | `:a` | Switch active agent (interactive picker if no name given) |
| `:model <id>` | `:m` | Set model for this session only |
| `:config-model <id>` | `:cm` | Set default model (persistent) |
| `:reasoning-effort <lvl>` | `:re` | Set reasoning effort for session |
| `:config-reload` | `:cr` | Reset session overrides to global config |
| `:info` | `:i` | Show session info |
| `:tools` | `:t` | List available tools |
| `:skill` | | List available skills |
| `:login` | `:provider-login` | Login to a provider |
| `:logout` | | Logout from a provider |
| `:keyboard-shortcuts` | `:kb` | Show keyboard shortcuts |
| `:doctor` | | Run shell environment diagnostics |

---

## Command-Line Options

Here's a quick reference of Wissetty's command-line options:

| Option                              | Description                                                              |
| ----------------------------------- | ------------------------------------------------------------------------ |
| `-p, --prompt <PROMPT>`             | Direct prompt to process without entering interactive mode               |
| `-e, --event <EVENT>`               | Dispatch an event to the workflow in JSON format                         |
| `--conversation <CONVERSATION>`     | Path to a JSON file containing the conversation to execute               |
| `--conversation-id <ID>`            | Resume or continue an existing conversation by ID                        |
| `--agent <AGENT>`                   | Agent ID to use for this session                                         |
| `-C, --directory <DIR>`             | Change to this directory before starting                                 |
| `--sandbox <NAME>`                  | Create an isolated git worktree + branch for safe experimentation        |
| `--verbose`                         | Enable verbose logging output                                            |
| `-h, --help`                        | Print help information                                                   |
| `-V, --version`                     | Print version                                                            |

### Subcommands

```bash
# Conversations
wissetty conversation list                  # List all saved conversations
wissetty conversation resume <id>           # Resume a conversation in interactive mode
wissetty conversation new                   # Create a new conversation ID (prints it)
wissetty conversation dump <id>             # Export conversation as JSON
wissetty conversation compact <id>          # Compact conversation context
wissetty conversation retry <id>            # Retry last message
wissetty conversation clone <id>            # Clone a conversation
wissetty conversation rename <id> <name>    # Rename a conversation
wissetty conversation delete <id>           # Delete a conversation permanently
wissetty conversation info <id>             # Show conversation details
wissetty conversation stats <id>            # Show token usage statistics
wissetty conversation show <id>             # Show last assistant message

# Commits
wissetty commit                             # Generate AI commit message and commit
wissetty commit --preview                   # Generate commit message only (prints it)
wissetty commit fix the auth bug            # Pass extra context for the commit message

# Shell command suggestion
wissetty suggest "list files by size"       # Translate description to a shell command

# Providers
wissetty provider login                     # Add or update provider credentials (interactive)
wissetty provider logout                    # Remove provider credentials
wissetty list provider                      # List supported providers

# Models & agents
wissetty list model                         # List available models
wissetty list agent                         # List available agents

# MCP servers
wissetty mcp list                           # List configured MCP servers
wissetty mcp import '<json>'                # Add a server from JSON
wissetty mcp show <name>                    # Show server configuration
wissetty mcp remove <name>                  # Remove a server
wissetty mcp reload                         # Reload all servers and rebuild caches

# Other
wissetty info                               # Show config, active model, environment
wissetty list tool <agent-id>               # List tools for a specific agent
wissetty doctor                             # Run shell environment diagnostics
wissetty update                             # Show how to update (Wissetty never updates itself)
wissetty setup                              # Install ZSH plugin (updates .zshrc)
```

## Advanced Configuration

### Provider Configuration

Wissetty supports multiple AI providers. The recommended way to configure providers is using the interactive login command:

```bash
wissetty provider login
```

This will:

1. Show you a list of available providers
2. Guide you through entering the required credentials

#### Managing Provider Credentials

```bash
# Login to a provider (add or update credentials)
wissetty provider login

# Remove provider credentials
wissetty provider logout

# List supported providers
wissetty provider list
```

#### Deprecated: Environment Variables

> **⚠️ DEPRECATED**: Using `.env` files for provider configuration is deprecated and will be removed in a future version. Please use `wissetty provider login` instead.

For backward compatibility, Wissetty still supports environment variables. When a session starts and no credentials are stored yet, the ones found in environment variables are copied to file-based storage. Then choose the default model as described in [Configuration File](#configuration-file).

<details>
<summary><strong>Legacy Environment Variable Setup (Deprecated)</strong></summary>

<details>
<summary><strong>OpenRouter</strong></summary>

```bash
# .env
OPENROUTER_API_KEY=<your_openrouter_api_key>
```

</details>

<details>
<summary><strong>Requesty</strong></summary>

```bash
# .env
REQUESTY_API_KEY=<your_requesty_api_key>
```

</details>

<details>
<summary><strong>x-ai</strong></summary>

```bash
# .env
XAI_API_KEY=<your_xai_api_key>
```

</details>

<details>
<summary><strong>z.ai</strong></summary>

```bash
# .env
ZAI_API_KEY=<your_zai_api_key>

# Or for coding plan subscription
ZAI_CODING_API_KEY=<your_zai_coding_api_key>
```

</details>

<details>
<summary><strong>Cerebras</strong></summary>

```bash
# .env
CEREBRAS_API_KEY=<your_cerebras_api_key>
```

</details>

<details>
<summary><strong>Neuralwatt</strong></summary>

```bash
# .env
NEURALWATT_API_KEY=<your_neuralwatt_api_key>
```

</details>

<details>
<summary><strong>OrcaRouter</strong></summary>

```bash
# .env
ORCAROUTER_API_KEY=<your_orcarouter_api_key>
```

</details>

<details>
<summary><strong>Meta</strong></summary>

```bash
# .env
META_API_KEY=<your_meta_model_api_key>
```

</details>

<details>
<summary><strong>IO Intelligence</strong></summary>

```bash
# .env
IO_INTELLIGENCE_API_KEY=<your_io_intelligence_api_key>
```

</details>

<details>
<summary><strong>OpenAI</strong></summary>

```bash
# .env
OPENAI_API_KEY=<your_openai_api_key>
```

</details>

<details>
<summary><strong>Anthropic</strong></summary>

```bash
# .env
ANTHROPIC_API_KEY=<your_anthropic_api_key>
```

</details>

<details>
<summary><strong>Google Vertex AI</strong></summary>

**Setup Instructions:**

1. **Install Google Cloud CLI** and authenticate:

   ```bash
   gcloud auth login
   gcloud config set project YOUR_PROJECT_ID
   ```

2. **Get your authentication token**:

   ```bash
   gcloud auth print-access-token
   ```

3. **Use the token when logging in via Wissetty**:

   ```bash
   wissetty provider login
   # Select Google Vertex AI and enter your credentials
   ```

**Legacy `.env` setup:**

```bash
# .env
PROJECT_ID=<your_project_id>
LOCATION=<your_location>
VERTEX_AI_AUTH_TOKEN=<your_auth_token>
```

**Available Models:**
- Claude models: `claude-sonnet-4@20250514`
- Gemini models: `gemini-2.5-pro`, `gemini-2.0-flash`

Use the `/model` command in Wissetty CLI to see all available models.

</details>

<details>
<summary><strong>OpenAI-Compatible Providers</strong></summary>

```bash
# .env
OPENAI_API_KEY=<your_provider_api_key>
OPENAI_URL=<your_provider_url>
```

</details>

<details>
<summary><strong>Groq</strong></summary>

```bash
# .env
OPENAI_API_KEY=<your_groq_api_key>
OPENAI_URL=https://api.groq.com/openai/v1
```

</details>

<details>
<summary><strong>Amazon Bedrock</strong></summary>

To use Amazon Bedrock models with Wissetty, you'll need to first set up the [Bedrock Access Gateway](https://github.com/aws-samples/bedrock-access-gateway):

1. **Set up Bedrock Access Gateway**:

   - Follow the deployment steps in the [Bedrock Access Gateway repo](https://github.com/aws-samples/bedrock-access-gateway)
   - Create your own API key in Secrets Manager
   - Deploy the CloudFormation stack
   - Note your API Base URL from the CloudFormation outputs

2. **Configure in Wissetty**:

   ```bash
   wissetty provider login
   # Select OpenAI-compatible provider and enter your Bedrock Gateway details
   ```

**Legacy `.env` setup:**

```bash
# .env
OPENAI_API_KEY=<your_bedrock_gateway_api_key>
OPENAI_URL=<your_bedrock_gateway_base_url>
```

</details>

</details>

---

### Configuration File

The global configuration is stored in `~/.wissetty/.wissetty.toml`. The file only needs the values you want to change:

```bash
wissetty config path                                 # Print the location of the file
wissetty config list                                 # Show the effective configuration
wissetty config set model <provider-id> <model-id>   # Set the default provider and model
wissetty config set commit <provider-id> <model-id>  # Set the model for commit messages
wissetty config set suggest <provider-id> <model-id> # Set the model for command suggestions
wissetty config set reasoning-effort <level>         # none, minimal, low, medium, high, xhigh or max
```

`wissetty list provider` and `wissetty list model` show the available IDs. Log in to the provider with `wissetty provider login` before you select it. You can also edit the file directly:

```toml
# ~/.wissetty/.wissetty.toml
max_requests_per_turn = 100   # Requests an agent can make in one turn (default: 100)
max_tool_failure_per_turn = 3 # Tool failures allowed in one turn (default: 3)
temperature = 0.7             # 0.0 (focused) to 2.0 (creative); not set by default

[session]                     # Default provider and model
provider_id = "anthropic"
model_id = "<model-id>"

[commit]                      # Model for commit messages
provider_id = "openai"
model_id = "<model-id>"
```

When an agent reaches `max_requests_per_turn`, Wissetty asks whether to continue. The limits, `temperature` and the model can also be set for a single agent in the front-matter of its file, see [Customizing Agent Behavior](#customizing-agent-behavior). For rules that all agents should follow, use `AGENTS.md`.

[`wissetty.schema.json`](wissetty.schema.json) describes every option, and [`crates/forge_config/.wissetty.toml`](crates/forge_config/.wissetty.toml) holds the defaults.

### Environment Variables

Wissetty supports several environment variables for advanced configuration and fine-tuning. These can be set in your `.env` file or system environment.

<details>
<summary><strong>Retry Configuration</strong></summary>

Control how Wissetty handles retry logic for failed requests:

```bash
# .env
WISSETTY_RETRY__INITIAL_BACKOFF_MS=200    # Initial backoff time in milliseconds (default: 200)
WISSETTY_RETRY__BACKOFF_FACTOR=2          # Multiplier for backoff time (default: 2)
WISSETTY_RETRY__MAX_ATTEMPTS=8            # Maximum retry attempts (default: 8)
WISSETTY_RETRY__SUPPRESS_ERRORS=false     # Suppress retry error messages (default: false)
WISSETTY_RETRY__STATUS_CODES=429,500,502  # HTTP status codes to retry (default: 429,500,502,503,504,408,522,524,520,529)
```

</details>

<details>
<summary><strong>HTTP Configuration</strong></summary>

Fine-tune HTTP client behavior for API requests:

```bash
# .env
WISSETTY_HTTP__CONNECT_TIMEOUT_SECS=30                                # Connection timeout in seconds (default: 30)
WISSETTY_HTTP__READ_TIMEOUT_SECS=900                                  # Read timeout in seconds (default: 900)
WISSETTY_HTTP__POOL_IDLE_TIMEOUT_SECS=90                              # Pool idle timeout in seconds (default: 90)
WISSETTY_HTTP__POOL_MAX_IDLE_PER_HOST=5                               # Max idle connections per host (default: 5)
WISSETTY_HTTP__MAX_REDIRECTS=10                                       # Maximum redirects to follow (default: 10)
WISSETTY_HTTP__HICKORY=false                                          # Use Hickory DNS resolver (default: false)
WISSETTY_HTTP__TLS_BACKEND=default                                    # TLS backend: "default" or "rustls" (default: "default")
WISSETTY_HTTP__MIN_TLS_VERSION=1.2                                    # Minimum TLS version: "1.0", "1.1", "1.2", "1.3"
WISSETTY_HTTP__MAX_TLS_VERSION=1.3                                    # Maximum TLS version: "1.0", "1.1", "1.2", "1.3"
WISSETTY_HTTP__ADAPTIVE_WINDOW=true                                   # Enable HTTP/2 adaptive window (default: true)
WISSETTY_HTTP__KEEP_ALIVE_INTERVAL_SECS=60                            # Keep-alive interval in seconds (default: 60)
WISSETTY_HTTP__KEEP_ALIVE_TIMEOUT_SECS=10                             # Keep-alive timeout in seconds (default: 10)
WISSETTY_HTTP__KEEP_ALIVE_WHILE_IDLE=true                             # Keep-alive while idle (default: true)
WISSETTY_HTTP__ACCEPT_INVALID_CERTS=false                             # Accept invalid certificates (default: false) - USE WITH CAUTION
WISSETTY_HTTP__ROOT_CERT_PATHS=/path/to/cert1.pem,/path/to/cert2.crt  # Paths to root certificate files (PEM, CRT, CER format), multiple paths separated by commas
```

> **⚠️ Security Warning**: Setting `WISSETTY_HTTP__ACCEPT_INVALID_CERTS=true` disables SSL/TLS certificate verification, which can expose you to man-in-the-middle attacks. Only use this in development environments or when you fully trust the network and endpoints.

</details>

<details>
<summary><strong>Tool Configuration</strong></summary>

Configuring the tool calls settings:

```bash
# .env
WISSETTY_TOOL_TIMEOUT_SECS=300                        # Maximum execution time in seconds for a tool before it is terminated to prevent hanging the session. (default: 300)
WISSETTY_MAX_IMAGE_SIZE_BYTES=262144                  # Maximum image file size in bytes for read_image operations (default: 262144 - 256 KB)
WISSETTY_AUTO_OPEN_DUMP=false                         # Automatically open dump files in browser (default: false)
WISSETTY_DEBUG_REQUESTS=/path/to/debug/requests.json  # Append the body of every model request to this file (absolute or relative path)
```

</details>

<details>
<summary><strong>ZSH Plugin Configuration</strong></summary>

Configure the ZSH plugin behavior:

```bash
# .env
WISSETTY_BIN=wissetty  # Command to use for wissetty operations (default: "wissetty")
```

The `WISSETTY_BIN` environment variable allows you to customize the command used by the ZSH plugin when transforming `:` prefixed commands. If not set, it defaults to `"wissetty"`.

</details>

<details>
<summary><strong>Display Configuration</strong></summary>

Configure display options for the Wissetty UI and ZSH theme:

```bash
# .env
WISSETTY_CURRENCY_SYMBOL="$"           # Currency symbol for cost display in ZSH theme (default: "$")
WISSETTY_CURRENCY_CONVERSION_RATE=1.0  # Conversion rate for currency display (default: 1.0)
NERD_FONT=1                            # Enable Nerd Font icons in ZSH theme (default: auto-detected, set to "1" or "true" to enable, "0" or "false" to disable)
USE_NERD_FONT=1                        # Alternative variable for enabling Nerd Font icons (same behavior as NERD_FONT)
```

The `WISSETTY_CURRENCY_SYMBOL` and `WISSETTY_CURRENCY_CONVERSION_RATE` variables control how costs are displayed in the ZSH theme right prompt. Use these to customize the currency display for your region or preferred currency.

</details>

<details>
<summary><strong>System Configuration</strong></summary>

System-level environment variables (usually set automatically):

```bash
# .env
WISSETTY_CONFIG=/custom/config/dir             # Base directory for all Wissetty config files (default: ~/.wissetty)
WISSETTY_MAX_SEARCH_RESULT_BYTES=10240         # Maximum bytes for search results (default: 10240 - 10 KB)
WISSETTY_CUSTOM_HISTORY_PATH=/path/to/history  # Custom path for Wissetty history file (default: uses system default location)
WISSETTY_BANNER="Your custom banner text"      # Custom banner text to display on startup (default: the >>: logo and name)
WISSETTY_MAX_CONVERSATIONS=100                 # Maximum number of conversations to show in list (default: 100)
WISSETTY_MAX_LINE_CHARS=2000                   # Maximum characters per line for file read operations (default: 2000)
WISSETTY_MAX_STDOUT_LINE_CHARS=500             # Maximum characters per line for shell output (default: 500)
SHELL=/bin/zsh                                 # Shell to use for command execution (Unix/Linux/macOS)
COMSPEC=cmd.exe                                # Command processor to use (Windows)
```

</details>

<details>
<summary><strong>Logging Configuration</strong></summary>

Configure logging verbosity and output:

```bash
# .env
WISSETTY_LOG=forge=info  # Log filter level (default: forge=info)
```

The `WISSETTY_LOG` variable controls the logging level for Wissetty's internal operations using the standard tracing filter syntax. Common values:
- `forge=error` - Only errors
- `forge=warn` - Warnings and errors
- `forge=info` - Informational messages (default)
- `forge=debug` - Debug information
- `forge=trace` - Detailed tracing

Logs are written only to local daily files (the last 7 are kept). This build contains no telemetry.

</details>

---

<details>
<summary><strong>Model Context Protocol (MCP)</strong></summary>

The MCP feature allows AI agents to communicate with external tools and services. This implementation follows Anthropic's [Model Context Protocol](https://docs.anthropic.com/en/docs/claude-code/tutorials#set-up-model-context-protocol-mcp) design.

### MCP Configuration

Configure MCP servers using the CLI:

```bash
# List all MCP servers
wissetty mcp list

# Import a server from JSON
wissetty mcp import '<json>'

# Show server configuration details
wissetty mcp show <name>

# Remove a server
wissetty mcp remove <name>

# Reload servers and rebuild caches
wissetty mcp reload
```

Or manually create a `.mcp.json` file with the following structure:

```json
{
  "mcpServers": {
    "server_name": {
      "command": "command_to_execute",
      "args": ["arg1", "arg2"],
      "env": { "ENV_VAR": "value" }
    },
    "another_server": {
      "url": "http://localhost:3000/events"
    }
  }
}
```

MCP configurations are read from two locations (project-local takes precedence):

1. **Project-local:** `.mcp.json` in your project directory
2. **Global:** `~/.wissetty/.mcp.json`

#### Servers That Need a Sign-In

Run `wissetty mcp login <name>` to sign in to a server that uses OAuth, and `wissetty mcp logout <name>` to remove the stored sign-in. Most servers need no further settings. If yours requires a client registered in advance, add an `oauth` object; every field is optional:

```json
{
  "mcpServers": {
    "server_name": {
      "url": "https://example.com/mcp",
      "oauth": {
        "clientId": "my-client",
        "clientSecret": "{{env.MY_CLIENT_SECRET}}",
        "scopes": ["read"],
        "redirectUri": "http://127.0.0.1:8765/callback"
      }
    }
  }
}
```

`clientId` and `clientSecret` can refer to environment variables, as above. The redirect URI must be an `http` address on localhost. `authUrl` and `tokenUrl` replace the endpoints that the server announces. Set `"oauth": false` to turn OAuth off for a server.

### Example Use Cases

MCP can be used for various integrations:

- Web browser automation
- External API interactions
- Tool integration
- Custom service connections

### Usage in Multi-Agent Workflows

MCP tools can be used as part of multi-agent workflows, allowing specialized agents to interact with external systems as part of a collaborative problem-solving approach.

</details>

---

## Documentation

For comprehensive documentation on all features and capabilities, see the [docs directory](docs).

---

## Installation

This version has no telemetry, no Forge Services connection and no automatic updates. The upstream installer and packages provide a different build, so build from a checkout of this repository:

```bash
cargo install --locked --path crates/forge_main

# or with Nix
nix run .
```

---

## Community

Ask questions and talk about Wissetty on [Discord](https://discord.gg/2HmEMf9YKv).

Report bugs and suggest features in [GitHub issues](https://github.com/aigent-ist/wissetty/issues). See [CONTRIBUTING.md](CONTRIBUTING.md) before you send a change and [SECURITY.md](SECURITY.md) to report a vulnerability. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

---

## License

Licensed under the [Apache License 2.0](LICENSE). Original work Copyright 2025 Tailcall. See [NOTICE](NOTICE) for attribution.
