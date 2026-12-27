# Status with agent, model and token count in front of the prompt of the user.
# The plugin is required.
Get-Module Wissetty | ForEach-Object {
    & $_ {
        function _wissetty_prompt {
            $succeeded = $?
            $exitCode = $global:LASTEXITCODE
            $variables = (_wissetty_session_variables) + @{
                _WISSETTY_CONVERSATION_ID = $ConversationId
                _WISSETTY_ACTIVE_AGENT    = $ActiveAgent
                COLUMNS                   = [string][Console]::WindowWidth
            }
            $status = "$(_wissetty_start $Executable powershell, rprompt $variables -Quiet)".Trim()

            $global:LASTEXITCODE = $exitCode
            # Sets $? for the prompt that is called next
            if (-not $succeeded) { Write-Error 'failed' -ErrorAction Ignore }
            $prompt = -join (& $script:PreviousPrompt)
            if (-not $status) { return $prompt }
            # Empty lines at the start of the prompt stay above the status
            $text = $prompt.TrimStart("`r", "`n")
            $prompt.Substring(0, $prompt.Length - $text.Length) + "$status $text"
        }
        Set-Item function:global:prompt ${function:_wissetty_prompt}
    }
}
