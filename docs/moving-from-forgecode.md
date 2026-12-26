# Moving from ForgeCode

Wissetty reads the settings of ForgeCode, so you can try it before you change anything. This guide moves an existing setup step by step. ForgeCode keeps working until you remove it.

## Install alongside ForgeCode

Build it from a checkout of this repository:

```bash
cargo install --locked --path crates/forge_main
wissetty --version
```

The command is `wissetty`, so it does not replace an installed `forge`. [Getting started](getting-started.md#requirements) lists the requirements.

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

The `:` commands work as before, except for those [listed below](#legacy-names-and-removed-features). [ZSH integration](zsh.md) describes them.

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
- **Settings:** `services_url`, `sem_search_top_k`, `max_sem_search_results`, `auto_install_vscode_extension` and `use_text_patch_fallback`. They are ignored if they are still in your configuration file.

## Roll back

If you ran `wissetty config migrate`, your ForgeCode directory still holds everything from before the copy. Restore the shell setup from the `.zshrc.bak.<date>` file and use `forge` again. Conversations you had in Wissetty stay in `~/.wissetty`.

## Troubleshoot migration

- **`config migrate` says that `~/.wissetty` already exists:** it never overwrites or merges. To copy again, first move that directory somewhere else.
- **Wissetty still uses another directory after the copy:** `WISSETTY_CONFIG` or `FORGE_CONFIG` is set and takes precedence. Remove it from your shell configuration.
- **`:` commands still start `forge`:** the ForgeCode plugin is still loaded in `.zshrc`, see [Switch the ZSH integration](#switch-the-zsh-integration).

For other problems see [Troubleshooting](troubleshooting.md), or report them in [GitHub issues](https://github.com/aigent-ist/wissetty/issues).
