#!/usr/bin/env bash

# Status with agent, model and token count in the prompt. The text is kept in a
# variable and the prompt refers to it, so Bash never evaluates the text. The
# last prompt hook of the plugin calls this function, so the plugin is required.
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
    _WISSETTY_STATUS="${_WISSETTY_STATUS:+$_WISSETTY_STATUS }"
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
        PS1="$start"'${_WISSETTY_STATUS-}'"$rest"
    fi
}
