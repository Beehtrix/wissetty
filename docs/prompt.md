# Status in your own prompt

The [theme of the plugin](zsh.md#layout-of-the-prompt) shows agent, model and token usage without further settings. If you build your prompt yourself or use a prompt tool, you can choose the place of this status. You need two things:

- `WISSETTY_PROMPT_LAYOUT=off`: the theme is loaded, but does not change your prompt. The setting stays when you run the setup again, and the doctor reports it as your choice.
- `wissetty_prompt_info`: a function of the ZSH, Bash and PowerShell plugin. It returns the status of the current session with the colors for that shell, and works without the theme.

Put the setting and your prompt before the block of Wissetty in the startup file. Then open a new terminal.

You can also ask Wissetty to do it: `: add the wissetty status to my prompt, next to the time`. The [built-in skill](customization.md#built-in-skills) `customize-prompt` finds the right file, asks before it changes it and makes a copy.

## Plain prompt

ZSH, in `.zshrc`:

```zsh
WISSETTY_PROMPT_LAYOUT=off
setopt PROMPT_SUBST
RPROMPT='$(wissetty_prompt_info) %T'
```

Bash, in `.bashrc`:

```bash
WISSETTY_PROMPT_LAYOUT=off
PS1='$(wissetty_prompt_info)\n\w \$ '
```

Keep the single quotes in ZSH and Bash. With double quotes the shell calls the function only once, before the plugin is loaded.

PowerShell, in your profile:

```powershell
$env:WISSETTY_PROMPT_LAYOUT = 'off'
function prompt { "$(wissetty_prompt_info)`n$PWD> " }
```

In PowerShell, `$?` is true after the function was called inside a string. If your prompt shows `$?`, save it in the first line of `prompt`. `$LASTEXITCODE` does not change.

## Powerlevel10k

Powerlevel10k is for ZSH only and replaces the right prompt, so the setting `off` is not necessary. The plugin has a segment with the name `wissetty`. Add it to the end of the list in `~/.p10k.zsh`:

```zsh
typeset -g POWERLEVEL9K_RIGHT_PROMPT_ELEMENTS=(
  # ... your other elements
  wissetty
)
```

Then run `exec zsh`. `POWERLEVEL9K_LEFT_PROMPT_ELEMENTS` works too. `wissetty zsh doctor` warns when the segment is missing.

## Starship

In ZSH, add the status to the right prompt after the line that starts Starship:

```zsh
WISSETTY_PROMPT_LAYOUT=off
eval "$(starship init zsh)"
RPROMPT='$(wissetty_prompt_info)'"$RPROMPT"
```

In Bash and PowerShell, Starship builds the whole prompt. Save the status in a variable before each prompt and show the variable in `starship.toml`.

Bash:

```bash
WISSETTY_PROMPT_LAYOUT=off
save_wissetty_status() {
  AI_STATUS=$(wissetty_prompt_info)
  # Starship adds its own marks around colors
  export AI_STATUS=${AI_STATUS//[$'\001\002']}
}
starship_precmd_user_func=save_wissetty_status
eval "$(starship init bash)"
```

PowerShell:

```powershell
$env:WISSETTY_PROMPT_LAYOUT = 'off'
function Invoke-Starship-PreCommand { $env:AI_STATUS = wissetty_prompt_info }
Invoke-Expression (&starship init powershell)
```

`starship.toml` for both. Put `${env_var.AI_STATUS}` where you want the status:

```toml
format = '${env_var.AI_STATUS}$line_break$directory$character'

[env_var.AI_STATUS]
format = '$env_value'
```

## oh-my-posh

In ZSH, set the right prompt after oh-my-posh. This replaces a right prompt of your oh-my-posh theme:

```zsh
WISSETTY_PROMPT_LAYOUT=off
eval "$(oh-my-posh init zsh --config ~/theme.omp.json)"
show_wissetty_status() { RPROMPT=$(wissetty_prompt_info) }
add-zsh-hook precmd show_wissetty_status
```

After a `:` command, such as `:sage`, this status changes only when you press Enter again. oh-my-posh turns off the ZSH option that the other examples use.

In Bash and PowerShell, save the status in a variable before each prompt. oh-my-posh does not accept colors in a variable, so the examples remove them.

Bash:

```bash
WISSETTY_PROMPT_LAYOUT=off
eval "$(oh-my-posh init bash --config ~/theme.omp.json)"
set_poshcontext() {
  AI_STATUS=$(wissetty_prompt_info | sed $'s/\001[^\002]*\002//g')
  export AI_STATUS
}
```

PowerShell:

```powershell
$env:WISSETTY_PROMPT_LAYOUT = 'off'
oh-my-posh init pwsh --config ~/theme.omp.json | Invoke-Expression
function Save-WissettyStatus { $env:AI_STATUS = (wissetty_prompt_info) -replace '\e\[[\d;]*m' }
New-Alias -Name Set-PoshContext -Value Save-WissettyStatus -Scope Global -Force
```

Add this segment to a block of your theme for both shells:

```json
{
  "type": "text",
  "style": "plain",
  "foreground": "darkGray",
  "template": "{{ .Env.AI_STATUS }} "
}
```

Programs that you start from the shell also get the variable `AI_STATUS`. A shell without the plugin that you start there therefore shows the last status.
