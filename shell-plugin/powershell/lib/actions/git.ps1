# Commits

# Creates a commit message and returns it. The progress goes to the terminal.
function _wissetty_commit([string]$Text, [string[]]$Options = @()) {
    $arguments = @('commit') + $Options + '--max-diff' + $MaxCommitDiff
    if ($Text) { $arguments += $Text }
    _wissetty_start $Executable $arguments @{ FORCE_COLOR = 'true'; CLICOLOR_FORCE = '1' } -Capture
}

function _wissetty_action_commit([string]$Text) {
    $null = _wissetty_commit $Text
}

function _wissetty_action_commit_preview([string]$Text) {
    $message = _wissetty_commit $Text --preview
    if (-not $message) { return }
    $null = _wissetty_start git diff, --staged, --quiet -Quiet
    # Nothing is staged, so commit all changes
    $option = if ($ExitCode -eq 0) { '-am' } else { '-m' }
    $message = [Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent($message)
    $script:Prefill = "git commit $option '$message'"
}
