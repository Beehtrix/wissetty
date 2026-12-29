# Status of the session for the prompt

# Returns agent, model and token count of this session with ANSI colors. Public:
# users call it in their own prompt, so the name must not change. Keeps $? and
# $LASTEXITCODE for the rest of that prompt.
function wissetty_prompt_info {
    [CmdletBinding()]
    param()
    $succeeded = $?
    $variables = (_wissetty_session_variables) + @{
        _WISSETTY_CONVERSATION_ID = $ConversationId
        _WISSETTY_ACTIVE_AGENT    = $ActiveAgent
        COLUMNS                   = [string][Console]::WindowWidth
    }
    "$(_wissetty_start $Executable powershell, rprompt $variables -Quiet)".Trim()
    if (-not $succeeded) {
        # Only an error of the function itself sets $? for its caller
        $ErrorActionPreference = 'Ignore'
        $PSCmdlet.WriteError([Management.Automation.ErrorRecord]::new([Exception]::new('failed'), 'failed', 'NotSpecified', $null))
    }
}
