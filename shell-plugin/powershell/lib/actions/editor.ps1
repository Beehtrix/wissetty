# Editor and command suggestions

function _wissetty_action_editor([string]$Text) {
    # Keeps the text when the editor fails
    if ($Text) { $script:Prefill = ": $Text" }

    $folder = Join-Path (Get-Location -PSProvider FileSystem).ProviderPath .wissetty
    $file = Join-Path $folder WISSETTY_EDITMSG.md
    try {
        $null = [IO.Directory]::CreateDirectory($folder)
        [IO.File]::WriteAllText($file, $(if ($Text) { "$Text`n" } else { '' }))
        $succeeded = _wissetty_open_editor $file
        $content = [IO.File]::ReadAllText($file).Replace("`r", '').TrimEnd("`n")
        [IO.File]::Delete($file)
    } catch {
        _wissetty_log error "Failed to edit ${file}: $($_.Exception.InnerException.Message)"
        return
    }

    if (-not $succeeded) { return }
    if ($content) {
        $script:Prefill = ": $content"
    } else {
        $script:Prefill = ''
        _wissetty_log info 'Editor closed with no content'
    }
}

function _wissetty_action_suggest([string]$Text) {
    if (-not $Text) {
        _wissetty_log error 'Please provide a command description'
        return
    }
    $command = _wissetty_exec suggest, $Text -Capture @{
        FORCE_COLOR       = 'true'
        CLICOLOR_FORCE    = '1'
        _WISSETTY_SUGGEST_SHELL = 'PowerShell 7'
    }
    if ($command) {
        $script:Prefill = $command
    } else {
        _wissetty_log error 'Failed to generate command'
    }
}
