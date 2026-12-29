---
name: customize-prompt
description: Show the Wissetty status (agent, model, tokens) in the user's own shell prompt, or move it to another place there, in ZSH, Bash or PowerShell, also with Powerlevel10k, Starship or oh-my-posh. Use when the user wants the Wissetty status in their prompt, next to the time for example, or when it is missing, doubled or in the wrong place.
---

# Customize Prompt

The Wissetty shell plugin has a public function, `wissetty_prompt_info`, that prints the status of the current session formatted for its shell. It works without the Wissetty theme. This skill adds it to the prompt that the user already has. It does not design a new prompt and does not install prompt tools or fonts.

Use only these public names. Everything else in the plugin can change:

- `wissetty_prompt_info`: the function, in ZSH, Bash and PowerShell
- `wissetty`: the segment for Powerlevel10k
- `WISSETTY_PROMPT_LAYOUT`: with `off`, the Wissetty theme leaves the prompt alone

The status depends on variables of the running shell that are not exported. An external program, such as a custom module of Starship or a command segment of oh-my-posh, therefore cannot show it: it would see the default model and no session. The shell itself must call the function.

## 1. Find what draws the prompt

Shell files can hold tokens and passwords. Search them for the lines you need instead of reading them whole, and never repeat a secret value.

1. **Shell:** ask or check which shell the user means. `$SHELL` is only the login shell.
2. **File:**
   - ZSH: `.zshrc` in `$ZDOTDIR`, or in the home directory if that is not set. `.zshenv` can set `ZDOTDIR`.
   - Bash: `~/.bashrc`. A login shell reads only the first of `~/.bash_profile`, `~/.bash_login` and `~/.profile`, which may or may not load `~/.bashrc`.
   - PowerShell: the path in `$PROFILE`, asked from `pwsh` itself.
3. **Prompt tool:** search these files, and the files they load, for `p10k`, `starship init`, `oh-my-posh init`, `ZSH_THEME`, `PROMPT`, `RPROMPT`, `PS1`, `PROMPT_COMMAND` and `function prompt`. Powerlevel10k is configured in `~/.p10k.zsh` or the file in `POWERLEVEL9K_CONFIG_FILE`, Starship in `~/.config/starship.toml` or `$STARSHIP_CONFIG`, oh-my-posh in the theme named after `--config`. The last tool to set the prompt wins.
4. **Real file:** if a file is a link or is generated, by a dotfile manager or Nix for example, the change belongs in its source.
5. **Existing status:** search for `wissetty_prompt_info`, `_forge_prompt_info`, `zsh rprompt`, `prompt_forge` and `prompt_wissetty`. Older instructions used the internal function `_forge_prompt_info` or called `wissetty zsh rprompt`. Replace or move such a segment instead of adding a second one.
6. **Plugin:** the lines between `# >>> wissetty initialize >>>` and `# <<< wissetty initialize <<<` load it. If they are missing, the user first runs `wissetty zsh setup`, `wissetty bash setup` or, on Windows, `wissetty setup`. If the plugin is loaded but does not have `wissetty_prompt_info`, Wissetty must be updated first.

Never edit between these two markers: setup replaces that part. Your lines go before or after it.

## 2. Choose the change

Set `WISSETTY_PROMPT_LAYOUT` to `off` **before** the managed block whenever you place the status yourself. Otherwise the theme adds it a second time. In PowerShell write `$env:WISSETTY_PROMPT_LAYOUT = 'off'`.

**Powerlevel10k:** add `wissetty` to `POWERLEVEL9K_RIGHT_PROMPT_ELEMENTS` or `POWERLEVEL9K_LEFT_PROMPT_ELEMENTS` in its configuration file, at the wanted place, such as before `time`. The plugin contains the segment. `p10k configure` writes this file again and removes the element; tell the user.

**ZSH, own prompt, framework theme or Starship:** after the line that sets the prompt:

```zsh
setopt PROMPT_SUBST
RPROMPT='$(wissetty_prompt_info)'"${RPROMPT:+ $RPROMPT}"
```

Without the theme, ZSH prints `$(…)` as plain text unless `PROMPT_SUBST` is set, so keep the `setopt` line. The single quotes matter too: the function must run for every prompt. To place it next to the time, put `$(wissetty_prompt_info)` beside `%T` or `%*` in the existing value.

**ZSH with oh-my-posh:** it sets `RPROMPT` again for every prompt and turns `PROMPT_SUBST` off, so add the finished text in a hook, after `oh-my-posh init`:

```zsh
_my_wissetty_status() { RPROMPT="$(wissetty_prompt_info)${RPROMPT:+ $RPROMPT}" }
autoload -Uz add-zsh-hook
add-zsh-hook precmd _my_wissetty_status
```

**Bash, own prompt:** after the line that sets `PS1`:

```bash
PS1='$(wissetty_prompt_info) '"$PS1"
```

If `PS1` shows `$?`, put the status after it, because the call changes `$?`.

**Bash with Starship, oh-my-posh or another tool that sets `PS1` for every prompt:** add a function that runs last, after the tool's own line:

```bash
_my_wissetty_status() { PS1='$(wissetty_prompt_info) '"$PS1"; }
PROMPT_COMMAND="${PROMPT_COMMAND:+$PROMPT_COMMAND$'\n'}_my_wissetty_status"
```

Use this only if the tool really sets `PS1` anew each time. Otherwise the status is added once more with every prompt.

**PowerShell:** wrap the prompt after the tool has set it and before the managed block, which stays at the end of the file. Keep the old function, and call it first so that it still sees `$?` and `$LASTEXITCODE`:

```powershell
$global:MyPreviousPrompt = $function:prompt
function global:prompt {
    $text = (& $global:MyPreviousPrompt) -join ''
    $exitCode = $global:LASTEXITCODE
    $status = wissetty_prompt_info
    $global:LASTEXITCODE = $exitCode
    "$status $text"
}
```

If the user wants the status on the right but the shell or tool has no right prompt, say so and offer a place on the left.

## 3. Ask, back up, edit

1. Show the user each file and the exact lines you would add, change or remove. These files are outside the project: **wait for a clear yes before you edit them.**
2. Copy each file first and keep its permissions, for example `cp -p ~/.zshrc ~/.zshrc.bak.$(date +%Y%m%d-%H%M%S)`. Copy only to the same directory: the file may hold secrets.
3. Make the smallest change that works, and nothing else.

## 4. Check

1. Check the syntax with `zsh -n <file>` or `bash -n <file>`. If it fails, restore the copy.
2. Start a new interactive shell and check that the function exists and the setting is right, for example `zsh -ic 'whence -w wissetty_prompt_info; print -r -- "$WISSETTY_PROMPT_LAYOUT"'`, `bash -ic 'type -t wissetty_prompt_info'` or `pwsh -Command 'Get-Command wissetty_prompt_info'`. Such a shell draws no prompt, so it does not prove that the status is in the right place.
3. Ask the user to open a new terminal, or to run `exec zsh`, `exec bash` or `pwsh`, and to say whether the status appears once and at the wanted place. If not, continue from step 1 with what they see.

At the end, name the changed files, the copies and the exact command that brings each copy back, for example `cp -p ~/.zshrc.bak.<date> ~/.zshrc`.
