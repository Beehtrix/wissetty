# Getting started

This page takes you from installation to a first answer, and explains how to update and remove Wissetty. If you already use ForgeCode, read [Moving from ForgeCode](moving-from-forgecode.md) as well.

## Requirements

- An account or API key for at least one [AI provider](providers.md), or a local model server such as Ollama
- Linux, macOS or Windows
- Git, for commit messages, sandboxes and the project overview the agent receives
- ZSH 5.0 or newer, only for the optional [ZSH integration](zsh.md)
- A [Nerd Font](https://www.nerdfonts.com/), only for the icons. Set `NERD_FONT=0` if your terminal shows boxes instead of icons.

## Install Wissetty

Build it from source with a [Rust toolchain](https://rustup.rs/):

```bash
git clone https://github.com/aigent-ist/wissetty.git
cd wissetty
cargo install --locked --path crates/forge_main
```

`rustup` picks the compiler version from `rust-toolchain.toml`. The internal crates still have names that start with `forge_`; the installed command is `wissetty`.

With Nix, run it from the checkout without installing:

```bash
nix run .
```

Check the installation:

```bash
wissetty --version
```

If the shell does not find the command, add Cargo's `bin` directory (usually `~/.cargo/bin`) to your `PATH`.

## Sign in and run your first prompt

Sign in to a provider. Wissetty lets you choose one and asks for what it needs, such as an API key or a browser login:

```bash
wissetty provider login
```

Then open the directory you want to work in and start Wissetty:

```bash
cd path/to/your/project
wissetty
```

If no model is selected yet, choose one from the list. Type a question at the prompt:

```text
Explain how this project is organised and where the entry points are.
```

Leave with `/exit` or Ctrl+D.

To ask one question without opening the interactive mode, use `-p`:

```bash
wissetty -p "Which tests cover the login code?"
```

The agent can change files and run commands with your user's rights, and by default it does not ask first. Read [Security and privacy](security-and-privacy.md) before you use it on something important.

Next steps:

- [Usage](usage.md) describes the three ways to work with Wissetty.
- [ZSH integration](zsh.md) lets you type `: your question` at the normal shell prompt. Set it up with `wissetty zsh setup`.
- [Customization](customization.md) explains how to give the agent instructions for your project.

## Update Wissetty

Wissetty never updates itself. `wissetty update` only prints how to update your kind of installation. For an installation from source, run in the checkout:

```bash
git pull
cargo install --locked --path crates/forge_main
```

Open a new terminal afterwards if you use the ZSH plugin.

## Uninstall and manage local data

1. If you use the ZSH integration, remove the lines from `# >>> wissetty initialize >>>` to `# <<< wissetty initialize <<<` from your `.zshrc`.
2. Remove the program:

   ```bash
   cargo uninstall forge_main
   ```

3. Settings, credentials and conversations stay in the data directory. `wissetty config path` shows the configuration file in it, usually `~/.wissetty/.wissetty.toml`. Delete the directory only if you no longer need anything in it. If the path is in `~/.forge` or `~/forge`, ForgeCode uses the same directory.

[Security and privacy](security-and-privacy.md#credentials-conversations-and-logs-on-disk) lists what the directory contains.
