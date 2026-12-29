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

The status depends on variables of the running shell that are not exported. An external program, such as a custom module of Starship or a command segment of oh-my-posh, therefore cannot get it itself: it would see the default model and no session. The shell must call the function and can then hand over the finished text.

## 1. Find what draws the prompt

Shell files can hold tokens and passwords. Search them for the lines you need instead of reading them whole, and never repeat a secret value.

1. **Shell:** ask or check which shell the user means. `$SHELL` is only the login shell.
2. **File:**
   - ZSH: `.zshrc` in `$ZDOTDIR`, or in the home directory if that is not set. `.zshenv` can set `ZDOTDIR`.
   - Bash: `~/.bashrc`. A login shell reads only the first of `~/.bash_profile`, `~/.bash_login` and `~/.profile`, which may or may not load `~/.bashrc`.
   - PowerShell: the path in `$PROFILE`, asked from `pwsh` itself.
3. **Prompt tool:** search these files, and the files they load, for `p10k`, `starship init`, `oh-my-posh init`, `ZSH_THEME`, `PROMPT`, `RPROMPT`, `PS1`, `PROMPT_COMMAND` and `function prompt`. Powerlevel10k is configured in `~/.p10k.zsh` or the file in `POWERLEVEL9K_CONFIG_FILE`, Starship in `~/.config/starship.toml` or `$STARSHIP_CONFIG`, oh-my-posh in the theme named after `--config`. The last tool to set the prompt wins.
4. **Real file:** if a file is a link or is generated, by a dotfile manager or Nix for example, the change belongs in its source.
5. **Existing status:** search for `wissetty_prompt_info`, `_forge_prompt_info`, `zsh rprompt`, `prompt_forge`, `prompt_wissetty` and `AI_STATUS`. Older instructions used the internal function `_forge_prompt_info` or called `wissetty zsh rprompt`. Replace or move such a segment instead of adding a second one. Compare what it shows with `wissetty_prompt_info`, which prints only the agent, the tokens, the cost, the model and the reasoning effort. Older segments often add more, such as the provider.
6. **Plugin:** the lines between `# >>> wissetty initialize >>>` and `# <<< wissetty initialize <<<` load it. If they are missing, the user first runs `wissetty zsh setup`, `wissetty bash setup` or, on Windows, `wissetty setup`. If the plugin is loaded but does not have `wissetty_prompt_info`, Wissetty must be updated first.

Never edit between these two markers: setup replaces that part.

## 2. Choose the change

Set `WISSETTY_PROMPT_LAYOUT=off` **before** the managed block, or the theme shows the status a second time. In PowerShell write `$env:WISSETTY_PROMPT_LAYOUT = 'off'`. Only Powerlevel10k does not need it. Your other lines go before the block too.

**Powerlevel10k:** add `wissetty` to `POWERLEVEL9K_RIGHT_PROMPT_ELEMENTS` or `POWERLEVEL9K_LEFT_PROMPT_ELEMENTS` in its configuration file, at the wanted place, such as before `time`. The plugin contains the segment, so do not write a function for it. If an older segment of the user exists, put `wissetty` in place of its element and remove its function.

Only if the user wants to keep something that `wissetty` does not show, such as the provider, keep their function and change just the command that gets the status:

```zsh
function prompt_my_status() {
  local info="$(wissetty_prompt_info)"
  [[ -n "$info" ]] || return
  # ... what the user adds to $info
  p10k segment -t "${info# }"
}
```

`wissetty_prompt_info` is a function, not a variable: `$wissetty_prompt_info` without the parentheses is empty, and the status disappears. A segment with an own function does not change directly after a `:` command, only when the user presses Enter again; say so before you edit.

`p10k configure` writes this file again and removes the element; tell the user.

**ZSH, own prompt, framework theme or Starship:** after the line that sets the prompt:

```zsh
setopt PROMPT_SUBST
RPROMPT='$(wissetty_prompt_info)'"${RPROMPT:+ $RPROMPT}"
```

Without the theme, ZSH prints `$(…)` as plain text unless `PROMPT_SUBST` is set, so keep the `setopt` line. The single quotes matter too: the function must run for every prompt. To place the status next to the time, put `$(wissetty_prompt_info)` beside `%T` or `%*` in the existing value.

**ZSH with oh-my-posh:** it sets `RPROMPT` again for every prompt and turns `PROMPT_SUBST` off, so add the finished text in a hook, after `oh-my-posh init`:

```zsh
show_wissetty_status() { RPROMPT="$(wissetty_prompt_info)${RPROMPT:+ $RPROMPT}" }
autoload -Uz add-zsh-hook
add-zsh-hook precmd show_wissetty_status
```

After a `:` command, this status changes only when the user presses Enter again.

**Bash, own prompt:** put `$(wissetty_prompt_info)` into `PS1` at the wanted place, in single quotes, for example `PS1='$(wissetty_prompt_info) \t \w \$ '`. The function already marks its colors for Bash: do not put `\[` and `\]` around it. It keeps `$?`.

**PowerShell, own prompt:** put `$(wissetty_prompt_info)` into the string that the `prompt` function returns. If the prompt shows `$?`, save it in the first line of `prompt`.

**Starship in Bash or PowerShell:** a function saves the finished text in a variable before each prompt, and Starship shows the variable. In Bash, before `starship init`:

```bash
save_wissetty_status() {
  AI_STATUS=$(wissetty_prompt_info)
  # Starship adds its own marks around colors
  export AI_STATUS=${AI_STATUS//[$'\001\002']}
}
starship_precmd_user_func=save_wissetty_status
```

In PowerShell:

```powershell
function Invoke-Starship-PreCommand { $env:AI_STATUS = wissetty_prompt_info }
```

In `starship.toml`, put `${env_var.AI_STATUS}` into `format` at the wanted place, such as before `$time`. If there is no `format`, use `'${env_var.AI_STATUS} $all'`:

```toml
[env_var.AI_STATUS]
format = '$env_value'
```

**oh-my-posh in Bash or PowerShell:** the same way, but it does not accept colors in a variable, so remove them. In Bash, after `oh-my-posh init`:

```bash
set_poshcontext() {
  AI_STATUS=$(wissetty_prompt_info | sed $'s/\001[^\002]*\002//g')
  export AI_STATUS
}
```

In PowerShell, after `oh-my-posh init`:

```powershell
function Save-WissettyStatus { $env:AI_STATUS = (wissetty_prompt_info) -replace '\e\[[\d;]*m' }
New-Alias -Name Set-PoshContext -Value Save-WissettyStatus -Scope Global -Force
```

In the theme, add a segment of type `text` with the template `{{ .Env.AI_STATUS }} ` to the wanted block. If the theme file belongs to oh-my-posh, change a copy and load that with `--config`.

If the user already has a function with one of these names, add the line to it instead of replacing it. Programs started from the shell also get `AI_STATUS`; tell the user.

## 3. Ask, back up, edit

1. Show the user each file and the exact lines you would add, change or remove. These files are outside the project: **wait for a clear yes before you edit them.** If the old segment shows more than the new one, name what would disappear and ask whether to keep it. To keep it, keep the user's own function and only make it call `$(wissetty_prompt_info)` instead of the old command.
2. Copy each file first and keep its permissions, for example `cp -p ~/.zshrc ~/.zshrc.bak.$(date +%Y%m%d-%H%M%S)`. Copy only to the same directory: the file may hold secrets.
3. Make the smallest change that works, and nothing else.

## 4. Check

1. Check the syntax with `zsh -n <file>` or `bash -n <file>`. If it fails, restore the copy.
2. Start a new interactive shell and check that the function exists and the setting is right, for example `zsh -ic 'whence -w wissetty_prompt_info; print -r -- "$WISSETTY_PROMPT_LAYOUT"'`, `bash -ic 'type -t wissetty_prompt_info'` or `pwsh -NoExit -Command '(Get-Command wissetty_prompt_info).Name; $env:WISSETTY_PROMPT_LAYOUT; exit'`. Without `-NoExit`, PowerShell does not load the plugin. Such a shell draws no prompt, so it does not prove that the status is in the right place.
3. Ask the user to open a new terminal, or to run `exec zsh`, `exec bash` or `pwsh`, and to say whether the status appears once and at the wanted place. If not, continue from step 1 with what they see.

Put every command that the user should run into a fenced code block, so that it can be copied unchanged.

At the end, name the changed files, the copies and the exact command that brings each copy back, for example `cp -p ~/.zshrc.bak.<date> ~/.zshrc`.
