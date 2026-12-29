#!/usr/bin/env bash

# Status with agent, model and token count in the prompt. The text is kept in a
# variable and the prompt refers to it, so Bash never evaluates the text. The
# last prompt hook of the plugin calls this function, so the plugin is required.

# Sets _WISSETTY_PROMPT_REST to the prompt $1 with the input on a line of its
# own. A prompt that has several lines already keeps its layout.
_wissetty_theme_split() {
    _WISSETTY_PROMPT_REST="$1"
    [[ "$1" != *$'\n'* && "$1" != *'\n'* ]] || return 0
    local sign='❯' body="$1"
    # The usual sign warns root, and a locale without UTF-8 cannot show the other
    if ((EUID == 0 || ${#sign} != 1)); then
        sign='\$'
    fi
    # Take the sign off the end, but keep colour codes that follow it
    local pattern='^(.*)([$#>]|❯)((\\\[[^]]*\\\]|[[:space:]])*)$'
    if [[ "$1" =~ $pattern && "${BASH_REMATCH[1]}${BASH_REMATCH[2]}" != *'\#' ]]; then
        body="${BASH_REMATCH[1]}"
        if [[ "${BASH_REMATCH[2]}" == '$' ]]; then
            body="${body%'\'}"
        fi
        body+="${BASH_REMATCH[3]}"
    fi
    body="${body%"${body##*[![:space:]]}"}"
    _WISSETTY_PROMPT_REST="${body:+$body\\n}$sign "
}

_wissetty_theme_update() {
    _WISSETTY_STATUS=""
    # Without this option Bash would show the reference itself
    shopt -q promptvars || return 0
    _WISSETTY_STATUS="$(
        _wissetty_export_session
        _WISSETTY_CONVERSATION_ID="$_WISSETTY_CONVERSATION_ID" \
            _WISSETTY_ACTIVE_AGENT="$_WISSETTY_ACTIVE_AGENT" COLUMNS="$COLUMNS" \
            command "$_WISSETTY_BIN" bash rprompt 2>/dev/null </dev/null
    )"
    _WISSETTY_STATUS="${_WISSETTY_STATUS# }"
    if [[ "$_WISSETTY_BLESH_STATE" == active ]]; then
        # ble.sh shows it on the right-hand side
        return 0
    fi
    local separator=$'\n'
    if [[ "${WISSETTY_PROMPT_LAYOUT-}" == inline ]]; then
        separator=" "
    fi
    _WISSETTY_STATUS="${_WISSETTY_STATUS:+$_WISSETTY_STATUS$separator}"
    # Add the reference again if a prompt theme has rebuilt the prompt. Empty
    # lines at the start of the prompt stay above the status.
    if [[ "$PS1" != *'${_WISSETTY_STATUS-}'* ]]; then
        local start="" rest="$PS1"
        while [[ "$rest" == $'\n'* || "$rest" == '\n'* ]]; do
            if [[ "$rest" == $'\n'* ]]; then
                start+=$'\n' rest="${rest#$'\n'}"
            else
                start+='\n' rest="${rest#'\n'}"
            fi
        done
        if [[ "$separator" != " " ]]; then
            _wissetty_theme_split "$rest"
            rest="$_WISSETTY_PROMPT_REST"
        fi
        # Kept to restore the prompt when the hooks are removed
        _WISSETTY_ORIGINAL_PS1="$PS1"
        PS1="$start"'${_WISSETTY_STATUS-}'"$rest"
        _WISSETTY_THEMED_PS1="$PS1"
    fi
}
