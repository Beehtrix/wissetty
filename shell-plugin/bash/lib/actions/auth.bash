#!/usr/bin/env bash

# Authentication action handlers

# Action handler: Login to provider
_wissetty_action_login() {
    local provider
    provider="$(_wissetty_select_with_query "$1" provider)"
    if [[ -n "$provider" ]]; then
        _wissetty_exec_interactive provider login "$provider" || return $?
        _wissetty_clear_session_model_for_provider "$provider"
    fi
}

# Drops the session model/provider set via :model once the given provider is
# the global default. A provider login writes the global config, which session
# overrides would otherwise keep masking. When the login was cancelled the
# global provider differs and the overrides are kept.
_wissetty_clear_session_model_for_provider() {
    [[ -z "$_WISSETTY_SESSION_MODEL" && -z "$_WISSETTY_SESSION_PROVIDER" ]] && return 0

    # `config get provider` prints the display name (ZaiCoding) while the
    # selector returns the id (zai_coding), so compare letters and digits only.
    local active selected="${1//[^[:alnum:]]/}"
    active="$(command "$_WISSETTY_BIN" config get provider 2>/dev/null)"
    active="${active//[^[:alnum:]]/}"
    if [[ "${active,,}" == "${selected,,}" ]]; then
        _WISSETTY_SESSION_MODEL=""
        _WISSETTY_SESSION_PROVIDER=""
    fi
}

# Action handler: Logout from provider
_wissetty_action_logout() {
    local provider
    provider="$(_wissetty_select_with_query "$1" provider --configured)"
    if [[ -n "$provider" ]]; then
        _wissetty_exec provider logout "$provider"
    fi
}
