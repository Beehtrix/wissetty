# PowerShell Doctor - Diagnostic tool for the Wissetty environment
# Must run in Windows PowerShell 5.1, to be able to report an old version

[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
$escape = [string][char]27
$bold = "$escape[1m"
$dim = "$escape[2m"
$reset = "$escape[0m"
$counts = @{ OK = 0; ERROR = 0; WARN = 0 }

function Write-Section([string]$Title) { [Console]::WriteLine("`n$bold$Title$reset") }

function Write-Detail([string]$Text) { [Console]::WriteLine("  $dim$([char]0xB7) $Text$reset") }

function Write-Result([string]$Status, [string]$Text, [string]$Detail) {
    $color = @{ OK = 32; ERROR = 31; WARN = 33 }[$Status]
    [Console]::WriteLine("  $escape[0;${color}m[$Status]$reset $Text")
    $counts[$Status]++
    if ($Detail) { Write-Detail $Detail }
}

# Returns the path of a program
function Find-Program([string]$Name) {
    Get-Command -Name $Name -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty Source
}

[Console]::WriteLine("${bold}WISSETTY ENVIRONMENT DIAGNOSTICS$reset")

Write-Section 'Shell Environment'
if ($PSVersionTable.PSVersion -ge [version]'7.4') {
    Write-Result OK "PowerShell: $($PSVersionTable.PSVersion)"
} else {
    Write-Result ERROR "PowerShell: $($PSVersionTable.PSVersion)" 'Version 7.4 or later required: https://aka.ms/powershell'
}
$readLine = Get-Module PSReadLine -ListAvailable | Sort-Object Version -Descending | Select-Object -First 1
if ($readLine) {
    Write-Result OK "PSReadLine: $($readLine.Version)"
} else {
    Write-Result ERROR 'PSReadLine not found' 'The plugin needs it. Run: Install-Module PSReadLine'
}
$policy = "$(Get-ExecutionPolicy)"
if ($policy -in 'Restricted', 'AllSigned') {
    Write-Result ERROR "Execution policy: $policy" 'PowerShell does not load your profile. Run: Set-ExecutionPolicy -Scope CurrentUser RemoteSigned'
} else {
    Write-Result OK "Execution policy: $policy"
}

Write-Section 'Wissetty Installation'
$binary = Find-Program wissetty
if ($binary) {
    Write-Result OK "$(& $binary --version)"
    Write-Detail $binary
} else {
    Write-Result ERROR 'Wissetty binary not found in PATH' 'Install the wissetty binary and make sure it is in PATH'
}

Write-Section 'Plugin'
$userProfile = $PROFILE.CurrentUserCurrentHost
Write-Detail "Profile: $userProfile"
$lines = @()
if (Test-Path -LiteralPath $userProfile) { $lines = @(Get-Content -LiteralPath $userProfile) }
$last = -1
$theme = $false
for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match '^\s*[^#\s].*powershell plugin|^\s*wissetty powershell plugin') { $last = $i }
    if ($lines[$i] -match '^\s*[^#\s].*powershell theme|^\s*wissetty powershell theme') { $theme = $true }
}
if ($last -lt 0) {
    Write-Result ERROR 'Wissetty plugin is not in your profile' 'Run: wissetty powershell setup'
} else {
    Write-Result OK 'Wissetty plugin is in your profile'
    $after = @($lines | Select-Object -Skip ($last + 1)) -match '^[^#]*(EditMode|Set-PSReadLineKeyHandler|function\s+(global:)?prompt|oh-my-posh|starship)'
    if ($after) {
        Write-Result WARN 'Your profile changes keys or the prompt after the plugin' 'Move the wissetty block to the end of the profile'
    }
    if ($env:WISSETTY_PROMPT_LAYOUT -eq 'off') {
        Write-Result OK 'Your own prompt is used (WISSETTY_PROMPT_LAYOUT=off)'
    } elseif ($theme) {
        Write-Result OK 'Status in the prompt is on'
    } else {
        Write-Result WARN 'Status in the prompt is off' 'To see agent, model and tokens, run: wissetty powershell setup'
    }
}

Write-Section 'Dependencies'
Write-Result OK 'Interactive picker: built-in (nucleo-picker)'
foreach ($tool in @(
        @('fd', 'Enhanced file discovery', 'https://github.com/sharkdp/fd#installation'),
        @('bat', 'Enhanced preview', 'https://github.com/sharkdp/bat#installation'))) {
    if (Find-Program $tool[0]) {
        Write-Result OK "$($tool[0]): installed"
    } else {
        Write-Result WARN "$($tool[0]) not found" "$($tool[1]). See installation: $($tool[2])"
    }
}

Write-Section 'System'
$editor = @($env:WISSETTY_EDITOR, $env:FORGE_EDITOR, $env:EDITOR) -ne $null -ne '' | Select-Object -First 1
if ($editor) {
    Write-Result OK "Editor: $editor"
} else {
    Write-Result OK 'Editor: notepad.exe' 'To use another editor, set WISSETTY_EDITOR or EDITOR'
}
foreach ($name in 'CONFIG', 'EDITOR', 'BANNER', 'LOG', 'MAX_COMMIT_DIFF', 'TERM', 'TERM_MAX_COMMANDS') {
    if ([Environment]::GetEnvironmentVariable("FORGE_$name") -and -not [Environment]::GetEnvironmentVariable("WISSETTY_$name")) {
        Write-Result WARN "FORGE_$name is the old name" "Rename it to WISSETTY_$name"
    }
}

[Console]::WriteLine('')
if ($counts.ERROR) {
    [Console]::WriteLine("$escape[0;31m$($counts.ERROR) failed$reset, $($counts.WARN) warnings, $($counts.OK) passed")
    exit 1
}
[Console]::WriteLine("$escape[0;32m$($counts.OK) passed$reset, $($counts.WARN) warnings")
