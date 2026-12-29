# Moving from ForgeCode

Wissetty reads the settings of ForgeCode, so you can try it before you change anything. This guide moves an existing setup step by step. ForgeCode keeps working until you remove it.

## What is different from ForgeCode

Compared with the last state of ForgeCode, commit `a22b49288` of 31 October 2026. Features that no longer exist are [listed below](#legacy-names-and-removed-features). Changes between versions of Wissetty are described in its [releases](https://github.com/aigentist/wissetty/releases).

### Shell

- **Native Bash support.** ForgeCode has `:` only in ZSH. Wissetty brings it to [Bash](bash.md) 4.4 or newer, the default shell of most Linux distributions, with the same commands, pickers, Tab completion and prompt status. `wissetty bash setup` installs it, and no framework is needed.
- [ble.sh](bash.md#use-blesh) is supported as an option.
- **PowerShell support on Windows.** The `:` commands work in [PowerShell](powershell.md) 7.4 or newer. The Windows program supports only PowerShell; `wissetty zsh` does not exist there.
- In [ZSH](zsh.md) and Bash, Alt+: puts `:` before the text you typed, and Alt+E opens the text in your editor.
- `@` followed by Tab says when there are no files to choose from, instead of doing nothing.

### Privacy

- No telemetry. Logs stay on your computer and are kept for 7 days.
- No Forge Services: API keys, workspace indexes and source code are no longer sent there. The agent searches your files locally.
- No automatic updates and no automatic extension installs.

### Security

- A project's `.env` file can no longer set variables that run code, such as `BASH_ENV` or `LD_PRELOAD`, or turn protection off. It also cannot set a proxy, trusted certificates or options of package managers; set these in your shell.
- When restricted mode creates `permissions.yaml`, the file allows only reading, and Wissetty asks about everything else. In ForgeCode it allowed everything, so restricted mode had no effect. An existing file is not changed, so check yours.
- Restricted mode also checks MCP tools. If you already have a `permissions.yaml`, it asks about them until you add an `mcp` rule.
- "Accept and Remember" stores a command with the directory it runs in, so accepting `rm -rf build` in one project does not allow it in another. ForgeCode allowed it everywhere. Rules saved earlier have no `dir` and still apply in every directory.
- "Accept and Remember" stores exactly the command you accepted. ForgeCode stored `git status*`, which also allowed `git status; rm -rf .`. Rules saved earlier are not changed, so check yours.
- In restricted mode, an `allow` rule with a wildcard, such as `git *`, no longer allows a command line that can run another command, such as `git status; rm -rf .`. Wissetty asks instead.

### Models

- Current Claude, GPT and Gemini models are in the lists, up to Claude Opus 5.6 and Fable 5.2, GPT-6.3 and Gemini 4, along with GLM-5.4 for z.ai.
- One failing provider no longer hides the models of the others.
- Tools with optional parameters work with Gemini and with strict providers such as Kimi.
- Choosing a model asks the provider first instead of using a list that is up to 7 days old.
- Claude on Amazon Bedrock works with thinking turned on.

### MCP

- Expired OAuth tokens are refreshed instead of sent to the server.
- `mcp login` uses the `oauth` settings from `.mcp.json`.

### Skills

- Six [skills](customization.md#built-in-skills) are built in: `create-skill`, `create-agent`, `create-command`, `create-plan`, `execute-plan` and `customize-prompt`.

### Editing and terminal

- Syntax is checked on your computer after an edit.
- A patch that does not match the file exactly is rejected and the file stays unchanged.
- Source files that mention PDF or image data are read as text, not mistaken for a document.
- A missing attachment stops the message and names every path that was not found.
- One stray Windows line ending no longer converts the whole file.
- Agents that work in parallel ask one question at a time.
- Text after the name of your own command, as in `/check only the docs`, is sent together with the saved prompt. ForgeCode sent the text instead of the prompt.
- Your own commands in the shell can ask questions and read the answer.
- The waiting animation is drawn only in a terminal, so log files and CI output stay clean.
- A damaged character in a response ends with an error instead of a hang.

## Install alongside ForgeCode

[Install Wissetty](getting-started.md#install-wissetty) in any of the ways for your system. The command is `wissetty`, so it does not replace an installed `forge`.

## Copy settings and data

Until `~/.wissetty` exists, Wissetty works directly in the ForgeCode directory (`~/.forge` or `~/forge`) and both programs write to the same files. Give Wissetty its own copy before you start using it:

```bash
wissetty config migrate
wissetty config path
```

The second command should now print a path in `~/.wissetty`.

| ForgeCode | Wissetty |
| --- | --- |
| `.forge.toml` | `.wissetty.toml` |
| `.forge.db` (conversations) | `.wissetty.db` |
| `.forge_history` | `.wissetty_history` |
| credentials, agents, skills, commands and other files | same name |
| `logs`, `cache`, `builtin_skills` | not copied |

If the directory already holds a file under both names, for example because you used Wissetty in it, both keep their name, Wissetty uses the new one, and the command tells you.

The old directory is not changed. The copy contains your API keys, so protect `~/.wissetty` like the original.

## Select a provider and model

```bash
wissetty info
```

The `forge_services` provider was removed. If it was your default, prompts fail with `Provider ForgeServices is not available`. Sign in to another provider and choose a model:

```bash
wissetty provider login
wissetty list model
wissetty config set model <provider> <model>
```

[Supported providers](providers.md#supported-providers) lists the available ones.

## Switch the ZSH integration

```bash
wissetty zsh setup
```

This replaces the block between `# >>> forge initialize >>>` and `# <<< forge initialize <<<` in your `.zshrc` and saves the previous file as `.zshrc.bak.<date>`. If you load the ForgeCode plugin or theme with your own lines outside that block, such as `eval "$(forge zsh plugin)"`, remove them yourself. Then open a new terminal and run:

```bash
wissetty zsh doctor
```

The `:` commands work as before, except for those [listed below](#legacy-names-and-removed-features). [ZSH integration](zsh.md) describes them. To use them in Bash as well, run `wissetty bash setup`, see [Bash integration](bash.md).

## Legacy names and removed features

The old names below still work. When both are present, the new name wins.

| Old | New |
| --- | --- |
| `FORGE_*` environment variables | `WISSETTY_*` |
| `.forge/agents`, `.forge/skills`, `.forge/commands` in projects | `.wissetty/…` |
| `forge-*.md` templates in custom agents | `wissetty-*.md` |
| agent `forge` (`:forge`, `--agent forge`) | `wissetty` |

`FORGE_BIN` is the exception: it is only used when it points to a `wissetty` binary.

These features are no longer available:

- **Workspace indexing and semantic search:** the `workspace` commands, `:index` and the `:workspace-*` commands. The agent searches your files locally instead.
- **Automatic updates:** `wissetty update` only tells you how to update.
- **Installing the ForgeCode VS Code extension:** the `vscode` command was removed. The extension is a separate product that looks for the `forge` program.
- **Approximate patch matching:** a patch that does not match the file exactly is rejected and the file stays unchanged.
- **The skill and command `github-pr-description`:** ask the agent to open a pull request, and put the rules of your project into its `AGENTS.md` or into [a skill of your own](customization.md#create-a-skill).
- **Settings:** `services_url`, `sem_search_top_k`, `max_sem_search_results`, `auto_install_vscode_extension`, `use_text_patch_fallback`, and `model` and `max_tokens` under `compact`, which had no effect in ForgeCode either. They are ignored if they are still in your configuration file or, for `compact`, in an agent.

## Roll back

If you ran `wissetty config migrate`, your ForgeCode directory still holds everything from before the copy. Restore the shell setup from the `.zshrc.bak.<date>` file and use `forge` again. Conversations you had in Wissetty stay in `~/.wissetty`.

## Troubleshoot migration

- **`config migrate` says that `~/.wissetty` already exists:** it never overwrites or merges. To copy again, first move that directory somewhere else.
- **Wissetty still uses another directory after the copy:** `WISSETTY_CONFIG` or `FORGE_CONFIG` is set and takes precedence. Remove it from your shell configuration.
- **`:` commands still start `forge`:** the ForgeCode plugin is still loaded in `.zshrc`, see [Switch the ZSH integration](#switch-the-zsh-integration).

For other problems see [Troubleshooting](troubleshooting.md), or report them in [GitHub issues](https://github.com/aigentist/wissetty/issues).
