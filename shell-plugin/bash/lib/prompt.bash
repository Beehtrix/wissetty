#!/usr/bin/env bash

# Status of the session for the prompt. Public: users call it in their own
# prompt, so the name must not change.

# Prints agent, model and token count of this session, with the marks that
# Readline needs to measure the prompt. Keeps the status of the last command.
wissetty_prompt_info() {
    local last_status=$? text
    text="$(
        _wissetty_export_session
        _WISSETTY_CONVERSATION_ID="$_WISSETTY_CONVERSATION_ID" \
            _WISSETTY_ACTIVE_AGENT="$_WISSETTY_ACTIVE_AGENT" COLUMNS="$COLUMNS" \
            command "$_WISSETTY_BIN" bash rprompt 2>/dev/null </dev/null
    )"
    printf '%s' "${text# }"
    return "$last_status"
}
