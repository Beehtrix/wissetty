# !! Contents within this block are managed by 'wissetty powershell setup' !!
# !! Do not edit manually - changes will be overwritten !!
# Keep this block at the end: a later EditMode or prompt replaces the plugin.

if ($PSVersionTable.PSVersion -ge [version]'7.4' -and (Get-Module PSReadLine)) {
    # Load wissetty plugin (commands, completions, key bindings) and theme
    # (prompt with AI context). Wissetty prints UTF-8.
    $wissettyEncoding = [Console]::OutputEncoding
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    try {
        wissetty powershell plugin | Out-String | Invoke-Expression
        wissetty powershell theme | Out-String | Invoke-Expression
    } finally {
        [Console]::OutputEncoding = $wissettyEncoding
    }
}
