# Status with agent, model and token count, the prompt of the user and the input,
# each on a line of its own. The plugin is required.
Get-Module Wissetty | ForEach-Object {
    & $_ {
        # Number of lines that the theme adds to the prompt of the user. PSReadLine
        # needs it to draw the prompt again.
        $script:PromptLines = 0
        function script:_wissetty_add_prompt_lines([int]$Count) {
            $options = $ReadLine::GetOptions()
            $options.ExtraPromptLineCount = [Math]::Max(0, $options.ExtraPromptLineCount + $Count)
            $script:PromptLines = $Count
        }
        $ExecutionContext.SessionState.Module.OnRemove = { _wissetty_add_prompt_lines (-$PromptLines) }

        function _wissetty_prompt {
            $succeeded = $?
            $exitCode = $global:LASTEXITCODE
            $variables = (_wissetty_session_variables) + @{
                _WISSETTY_CONVERSATION_ID = $ConversationId
                _WISSETTY_ACTIVE_AGENT    = $ActiveAgent
                COLUMNS                   = [string][Console]::WindowWidth
            }
            $status = "$(_wissetty_start $Executable powershell, rprompt $variables -Quiet)".Trim()

            # The prompt of the user can set the number itself
            _wissetty_add_prompt_lines (-$PromptLines)
            $global:LASTEXITCODE = $exitCode
            # Sets $? for the prompt that is called next
            if (-not $succeeded) { Write-Error 'failed' -ErrorAction Ignore }
            $prompt = -join (& $script:PreviousPrompt)
            # Empty lines at the start of the prompt stay above the status
            $text = $prompt.TrimStart("`r", "`n")
            $start = $prompt.Substring(0, $prompt.Length - $text.Length)
            $separator = "`n"
            $lines = 0
            if ($env:WISSETTY_PROMPT_LAYOUT -eq 'inline') {
                $separator = ' '
            } elseif (-not $text.Contains("`n")) {
                # Take the sign off the end, but keep color codes that follow it. A
                # nested prompt has several signs.
                $count = 1
                if ($text -match '^(.*?)(>+|[$#\u276F])((?:\e\[[\d;]*m|\s)*)$') {
                    $count = $Matches[2].Length
                    $text = $Matches[1] + $Matches[3]
                }
                $text = $text.TrimEnd()
                if ($text) {
                    $text += "`n"
                    $lines++
                }
                # As a number, because PowerShell may read this script in another encoding
                $text += [string][char]0x276F * $count + ' '
            }
            if ($status) {
                $text = "$status$separator$text"
                if ($separator -eq "`n") { $lines++ }
            }
            _wissetty_add_prompt_lines $lines
            $start + $text
        }
        Set-Item function:global:prompt ${function:_wissetty_prompt}
    }
}
