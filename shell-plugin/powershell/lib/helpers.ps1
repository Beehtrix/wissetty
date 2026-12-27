# Core utility functions

# Runs a program in the current directory and waits for it. ProcessStartInfo
# passes the arguments unchanged, whatever $PSNativeCommandArgumentPassing says,
# and the variables reach only this process. The exit code is in
# $script:ExitCode.
#
# -Capture returns the output, -Quiet also hides errors and gives no input
function _wissetty_start([string]$Program, [string[]]$Arguments, [hashtable]$Variables = @{}, [switch]$Capture, [switch]$Quiet) {
    $start = [Diagnostics.ProcessStartInfo]::new($Program)
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    foreach ($name in $Variables.Keys) { $start.Environment[$name] = $Variables[$name] }
    $start.WorkingDirectory = (Get-Location -PSProvider FileSystem).ProviderPath
    $start.UseShellExecute = $false
    if ($Capture -or $Quiet) {
        $start.RedirectStandardOutput = $true
        $start.StandardOutputEncoding = [Text.UTF8Encoding]::new($false)
    }
    if ($Quiet) {
        $start.RedirectStandardError = $true
        $start.RedirectStandardInput = $true
    }

    $script:ExitCode = 127
    try {
        $process = [Diagnostics.Process]::Start($start)
    } catch {
        if (-not $Quiet) { _wissetty_log error "Failed to run ${Program}: $($_.Exception.InnerException.Message)" }
        return
    }
    if ($Quiet) {
        $process.StandardInput.Close()
        $process.BeginErrorReadLine()
    }
    if ($Capture -or $Quiet) { $process.StandardOutput.ReadToEnd().TrimEnd("`r", "`n") }
    $process.WaitForExit()
    $script:ExitCode = $process.ExitCode
}

# Returns the variables with the overrides of this session
function _wissetty_session_variables {
    $variables = @{}
    if ($SessionModel) { $variables['WISSETTY_SESSION__MODEL_ID'] = $SessionModel }
    if ($SessionProvider) { $variables['WISSETTY_SESSION__PROVIDER_ID'] = $SessionProvider }
    if ($SessionReasoningEffort) { $variables['WISSETTY_REASONING__EFFORT'] = $SessionReasoningEffort }
    $variables
}

# Returns the active agent
function _wissetty_agent {
    if ($ActiveAgent) { $ActiveAgent } else { 'wissetty' }
}

# Runs wissetty with the active agent, the terminal context and the session
# overrides, connected to the terminal unless its output is captured
function _wissetty_exec([string[]]$Arguments, [hashtable]$Variables = @{}, [switch]$Capture) {
    $all = (_wissetty_session_variables) + (_wissetty_context_variables) + $Variables
    _wissetty_start $Executable (@('--agent', (_wissetty_agent)) + $Arguments) $all -Capture:$Capture
    $global:LASTEXITCODE = $ExitCode
}

# Returns what wissetty prints, without the settings of this session
function _wissetty_query([string[]]$Arguments) {
    _wissetty_start $Executable $Arguments -Quiet
}

# Opens a picker and returns the selection. -Global ignores the session
# overrides.
function _wissetty_select([string[]]$Arguments, [string]$Query, [switch]$Global) {
    $variables = @{}
    if (-not $Global) { $variables = _wissetty_session_variables }
    $variables['CLICOLOR_FORCE'] = '0'
    $all = @('select') + $Arguments
    if ($Query) { $all += '--query', $Query }
    _wissetty_start $Executable $all $variables -Capture
}

# Opens the model picker and returns the model and the provider, or nothing
function _wissetty_select_model([string]$Query, [switch]$Global) {
    $lines = @((_wissetty_select model $Query -Global:$Global) -split '\r?\n')
    if ($lines.Count -ge 2) { $lines[0], $lines[1] }
}

# Loads the list of commands once
function _wissetty_load_commands {
    if (-not $Commands) { $script:Commands = _wissetty_query list, commands, --porcelain }
}

# Returns its arguments. PowerShell splits them.
function _wissetty_words { $args }

# Runs the editor of the user on a file and returns whether it succeeded. The
# setting may contain arguments and quoted paths.
function _wissetty_open_editor([string]$File) {
    $editor = _wissetty_setting EDITOR $env:EDITOR
    if (-not $editor) { $editor = 'notepad.exe' }
    $words = @($editor)
    if (-not (Test-Path -LiteralPath $editor)) {
        $words = @(Invoke-Expression "_wissetty_words $editor")
    }
    $program = Get-Command -Name $words[0] -CommandType Application -ErrorAction Ignore | Select-Object -First 1
    if (-not $program) {
        _wissetty_log error "Editor not found: $editor (set WISSETTY_EDITOR or EDITOR)"
        return $false
    }
    _wissetty_start $program.Source (@($words | Select-Object -Skip 1) + $File)
    if ($ExitCode -ne 0) {
        _wissetty_log error "Editor exited with error code $ExitCode"
    }
    $ExitCode -eq 0
}

# Prints a message formatted by log level: error, info, success, warning or
# debug. The colors match crates/forge_main/src/title_display.rs.
function _wissetty_log([string]$Level, [string]$Message) {
    $icon = [string][char]0x23FA
    switch ($Level) {
        'error' { $iconColor = 31; $textColor = 31 }
        'info' { $iconColor = 37; $textColor = 37 }
        'success' { $iconColor = 33; $textColor = 37 }
        'warning' { $iconColor = 93; $textColor = 93; $icon = "$([char]0x26A0)$([char]0xFE0F)" }
        default { $iconColor = 36; $textColor = 90 }
    }
    $time = Get-Date -Format 'HH:mm:ss'
    # A reset inside the message returns to the color of the message
    $Message = $Message.Replace($Reset, "$Reset$Escape[${textColor}m")
    Write-Host "$Escape[${iconColor}m$icon$Reset $Gray[$time]$Reset $Escape[${textColor}m$Message$Reset"
}
