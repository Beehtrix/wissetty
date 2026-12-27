# Getting started

This page takes you from installation to a first answer, and explains how to update and remove Wissetty. If you already use ForgeCode, read [Moving from ForgeCode](moving-from-forgecode.md) as well.

## Requirements

- An account or API key for at least one [AI provider](providers.md), or a local model server such as Ollama
- Linux, macOS, or Windows 10 or newer, on an x86-64 or ARM64 processor. [Differences between systems](#differences-between-systems) lists what does not work the same everywhere.
- Git, for commit messages, sandboxes and the project overview the agent receives
- ZSH 5.0, Bash 4.4 or, on Windows, PowerShell 7.4 or newer, only for the optional [ZSH](zsh.md), [Bash](bash.md) or [PowerShell](powershell.md) integration
- A [Nerd Font](https://www.nerdfonts.com/), only for the icons. Set `NERD_FONT=0` if your terminal shows boxes instead of icons.

## Prepare your system

To build Wissetty you need [Git](https://git-scm.com/), a [Rust toolchain](https://rustup.rs/) and a C compiler:

- **Linux:** install `gcc` or `clang` from your distribution, for example `sudo apt install build-essential` on Debian and Ubuntu.
- **macOS:** run `xcode-select --install`. It installs Apple's command line tools, which also contain Git.
- **Windows:** the `rustup` installer offers to install the Visual Studio C++ tools; accept that. If you install them yourself, choose the workload *Desktop development with C++*. On an ARM64 computer also add *C++ Clang Compiler for Windows* and *MSBuild support for LLVM (clang-cl) toolset* in the Visual Studio Installer.

In WSL, follow the steps for Linux.

## Install Wissetty

Build it from source. The commands are the same in a Linux or macOS shell and in PowerShell:

```bash
git clone https://github.com/aigent-ist/wissetty.git
cd wissetty
cargo install --locked --path crates/forge_main
```

`rustup` picks the compiler version from `rust-toolchain.toml`. The internal crates still have names that start with `forge_`; the installed command is `wissetty`.

With Nix on Linux or macOS, run it from the checkout without installing:

```bash
nix run .
```

Check the installation:

```bash
wissetty --version
```

If the shell does not find the command, add Cargo's `bin` directory to your `PATH`: usually `~/.cargo/bin`, on Windows `%USERPROFILE%\.cargo\bin`.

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
- The [ZSH](zsh.md), [Bash](bash.md) and [PowerShell](powershell.md) integrations let you type `: your question` at the normal shell prompt. Set them up with `wissetty setup`.
- [Customization](customization.md) explains how to give the agent instructions for your project.

## Differences between systems

| | Linux and macOS | Windows |
| --- | --- | --- |
| Shell that runs the agent's commands | `$SHELL`, otherwise `/bin/sh` | `%COMSPEC%`, normally `cmd.exe`, also when you start Wissetty in PowerShell |
| `:` prefix in the shell | In [ZSH](zsh.md) and [Bash](bash.md) | In [PowerShell](powershell.md) 7.4 or newer. Not in `cmd.exe`, Windows PowerShell 5.1 or Git Bash; use the interactive mode or `wissetty -p` there. In WSL, ZSH and Bash work as on Linux |
| `wissetty logs` | Works | Needs a `tail` program in the `PATH`. Without it, `wissetty logs --list` shows the files to open |
| Credential files | Readable only by you | Get the permissions of the data directory |
| Data directory | `~/.wissetty` | `%USERPROFILE%\.wissetty` |

Wissetty in WSL is the Linux program. It has its own data directory, separate from the one on Windows.

## Update Wissetty

Wissetty never updates itself. `wissetty update` only prints how to update your kind of installation. For an installation from source, run in the checkout:

```bash
git pull
cargo install --locked --path crates/forge_main
```

Open a new terminal afterwards if you use the shell plugin.

## Uninstall and manage local data

1. If you use a shell integration, remove the lines from `# >>> wissetty initialize >>>` to `# <<< wissetty initialize <<<` from your `.zshrc`, `.bashrc` or PowerShell profile (`$PROFILE`).
2. Remove the program:

   ```bash
   cargo uninstall forge_main
   ```

3. Settings, credentials and conversations stay in the data directory. `wissetty config path` shows the configuration file in it, usually `~/.wissetty/.wissetty.toml`. Delete the directory only if you no longer need anything in it. If the path is in `~/.forge` or `~/forge`, ForgeCode uses the same directory.

[Security and privacy](security-and-privacy.md#credentials-conversations-and-logs-on-disk) lists what the directory contains.
