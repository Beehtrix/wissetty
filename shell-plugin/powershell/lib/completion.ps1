# Tab opens the pickers

# Opens a picker below the first row of the line and draws the prompt again
function _wissetty_pick([string]$Kind, [string]$Query) {
    $ReadLine::SetCursorPosition(0)
    $before = [Console]::CursorTop
    _wissetty_select $Kind $Query
    $after = [Console]::CursorTop
    if ($after -ge $before) {
        $ReadLine::InvokePrompt()
        return
    }
    # The picker scrolled the screen, but PSReadLine still has the old row
    $top = [Math]::Max(0, $after - $ReadLine::GetOptions().ExtraPromptLineCount)
    [Console]::SetCursorPosition(0, $top)
    [Console]::Write("$([char]27)[J")
    $ReadLine::InvokePrompt($null, $top)
}

# Handles Tab: picks a command after `:`, or a file after `@` on a line that
# belongs to wissetty. On other lines only a lone `@` counts, because PowerShell
# completes `@name` itself.
function _wissetty_on_tab([int]$Index, $Key, $Argument) {
    $line = ''
    $cursor = 0
    $ReadLine::GetBufferState([ref]$line, [ref]$cursor)
    $left = $line.Substring(0, $cursor)
    $word = ($left -split '\s')[-1]

    if ($word -eq '@' -or ($word.StartsWith('@') -and $line -cmatch $LinePattern)) {
        $selected = _wissetty_pick file $word.Substring(1)
        $start = $cursor - $word.Length
        $length = $word.Length
        $text = "@[$selected]"
    } elseif ($left -cmatch $CommandPrefixPattern) {
        $selected = _wissetty_pick command $left.Substring(1)
        $start = 0
        $length = $line.Length
        $text = ":$selected "
    } else {
        _wissetty_run_binding $Index $Key $Argument
        return
    }

    if ($selected) {
        $ReadLine::Replace($start, $length, $text)
    } else {
        $ReadLine::SetCursorPosition($cursor)
    }
}
