# Start of the PowerShell plugin. Windows PowerShell 5.1 has to be able to parse
# the whole plugin, so that it can show the message below. The files contain
# only ASCII, because the output of a program may be read with another encoding.

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
    Write-Warning "Wissetty needs PowerShell 7.4 or later, this is $($PSVersionTable.PSVersion). Get it from https://aka.ms/powershell"
    return
}

# Nothing to do without a prompt: a command or a script was passed to pwsh
$wissettyArguments = @([Environment]::GetCommandLineArgs() | Select-Object -Skip 1)
if (-not ($wissettyArguments -match '^(--?|/)noe') -and
    ($wissettyArguments -match '^(--?|/)(c|co|com.*|cwa|f|fi.*|e|ec|en.*|noni.*)$|\.ps1$')) {
    return
}
if (-not (Get-Module PSReadLine)) {
    return
}

New-Module -Name Wissetty -ScriptBlock {
    # Settings of the user do not change how the plugin works
    Set-StrictMode -Off
    $script:ErrorActionPreference = 'Continue'

    # Path of the binary that generated the plugin. The files that npm installs
    # next to it would interpret the text of a prompt.
    $script:Executable = '@@WISSETTY_EXECUTABLE@@'
