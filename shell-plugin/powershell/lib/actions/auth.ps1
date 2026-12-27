# Login and logout

function _wissetty_action_login([string]$Text) {
    $provider = _wissetty_select provider $Text
    if (-not $provider) { return }
    _wissetty_exec provider, login, $provider
    if ($ExitCode -ne 0) { return }

    # The login may have changed the model, so an override for the same provider
    # must not hide it. The picker and the setting spell names differently.
    if ($SessionModel -or $SessionProvider) {
        $active = _wissetty_query config, get, provider
        if (($active -replace '[^a-zA-Z0-9]') -eq ($provider -replace '[^a-zA-Z0-9]')) {
            $script:SessionModel = ''
            $script:SessionProvider = ''
        }
    }
}

function _wissetty_action_logout([string]$Text) {
    $provider = _wissetty_select provider, --configured $Text
    if ($provider) { _wissetty_exec provider, logout, $provider }
}
