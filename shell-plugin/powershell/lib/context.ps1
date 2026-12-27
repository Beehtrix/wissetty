# Recent commands, which wissetty receives as context

# Returns whether PSReadLine writes a command to its history file. Commands that
# it keeps out may contain secrets.
function _wissetty_is_saved([string]$Line) {
    $options = Get-PSReadLineOption
    if ("$($options.HistorySaveStyle)" -eq 'SaveNothing') { return $false }
    if (-not $options.AddToHistoryHandler) { return $true }
    # Either a boolean or a value of AddToHistoryOption
    "$($options.AddToHistoryHandler.Invoke($Line))" -in 'True', 'MemoryAndFile'
}

# Records the typed command after it has finished
function _wissetty_context_record([bool]$Succeeded, $ExitCode) {
    $line = $TypedLine
    $script:TypedLine = $null
    if ($Term -ne 'true') { return }
    $entry = Get-History -Count 1
    if (-not $entry -or $entry.Id -eq $HistoryId) { return }
    $script:HistoryId = $entry.Id
    if (-not $line -or -not (_wissetty_is_saved $line)) { return }

    $code = 0
    if (-not $Succeeded) { $code = if ($ExitCode) { $ExitCode } else { 1 } }
    $script:TermEntries = @($TermEntries + @{
            Command = $line
            Code    = $code
            Time    = [DateTimeOffset]::new($entry.StartExecutionTime).ToUnixTimeSeconds()
        } | Select-Object -Last $TermMaxCommands)
}

# Returns the variables with the recent commands, as lists separated by the
# ASCII Unit Separator, because commands may contain colons and newlines
function _wissetty_context_variables {
    $variables = @{}
    if ($TermEntries.Count) {
        $separator = [string][char]0x1F
        $variables['_WISSETTY_TERM_COMMANDS'] = $TermEntries.Command -join $separator
        $variables['_WISSETTY_TERM_EXIT_CODES'] = $TermEntries.Code -join $separator
        $variables['_WISSETTY_TERM_TIMESTAMPS'] = $TermEntries.Time -join $separator
    }
    $variables
}
