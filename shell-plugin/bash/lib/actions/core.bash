#!/usr/bin/env bash

# Core action handlers for basic wissetty operations

# Action handler: Start a new conversation
_wissetty_action_new() {
    local input_text="$1" new_id

    # Clear conversation and save as previous (like cd -)
    _wissetty_clear_conversation
    _WISSETTY_ACTIVE_AGENT="wissetty"

    if [[ -n "$input_text" ]]; then
        # Send the text to the new conversation
        new_id="$(command "$_WISSETTY_BIN" conversation new)"
        _wissetty_switch_conversation "$new_id"
        _wissetty_exec_interactive -p "$input_text" --cid "$_WISSETTY_CONVERSATION_ID"
    else
        _wissetty_exec banner
    fi
}

# Action handler: Show session info
_wissetty_action_info() {
    if [[ -n "$_WISSETTY_CONVERSATION_ID" ]]; then
        _wissetty_exec info --cid "$_WISSETTY_CONVERSATION_ID"
    else
        _wissetty_exec info
    fi
}

# Action handler: Dump conversation
_wissetty_action_dump() {
    if [[ "$1" =~ ^[[:space:]]*(--)?html[[:space:]]*$ ]]; then
        _wissetty_handle_conversation_command dump --html
    else
        _wissetty_handle_conversation_command dump
    fi
}

# Action handler: Compact conversation
_wissetty_action_compact() {
    _wissetty_handle_conversation_command compact
}

# Action handler: Retry last message
_wissetty_action_retry() {
    _wissetty_handle_conversation_command retry
}

# Action handler: Show available commands (mirrors :help in the REPL)
_wissetty_action_help() {
    command "$_WISSETTY_BIN" list command
}

# Handles conversation commands that require an active conversation
_wissetty_handle_conversation_command() {
    local subcommand="$1"
    shift

    if [[ -z "$_WISSETTY_CONVERSATION_ID" ]]; then
        _wissetty_log error "No active conversation. Start a conversation first or use :conversation to see existing ones"
        return 0
    fi
    _wissetty_exec conversation "$subcommand" "$_WISSETTY_CONVERSATION_ID" "$@"
}
