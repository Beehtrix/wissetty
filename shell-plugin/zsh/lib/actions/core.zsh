#!/usr/bin/env zsh

# Core action handlers for basic wissetty operations

# Action handler: Start a new conversation
function _forge_action_new() {
    local input_text="$1"
    
    # Clear conversation and save as previous (like cd -)
    _forge_clear_conversation
    _WISSETTY_ACTIVE_AGENT="wissetty"
    
    echo
    
    # If input_text is provided, send it to the new conversation
    if [[ -n "$input_text" ]]; then
        # Generate new conversation ID and switch to it
        local new_id=$($_WISSETTY_BIN conversation new)
        _forge_switch_conversation "$new_id"
        
        # Execute the wissetty command with the input text
        _forge_exec_interactive -p "$input_text" --cid "$_WISSETTY_CONVERSATION_ID"
    else
        # Only show banner if no input text (starting fresh conversation)
        _forge_exec banner
    fi
}

# Action handler: Show session info
function _forge_action_info() {
    echo
    if [[ -n "$_WISSETTY_CONVERSATION_ID" ]]; then
        _forge_exec info --cid "$_WISSETTY_CONVERSATION_ID"
    else
        _forge_exec info
    fi
}

# Action handler: Dump conversation
function _forge_action_dump() {
    local input_text="$1"
    if [[ "$input_text" =~ "^[[:space:]]*(--)?html[[:space:]]*$" ]]; then
        _forge_handle_conversation_command "dump" "--html"
    else
        _forge_handle_conversation_command "dump"
    fi
}

# Action handler: Compact conversation
function _forge_action_compact() {
    _forge_handle_conversation_command "compact"
}

# Action handler: Retry last message
function _forge_action_retry() {
    _forge_handle_conversation_command "retry"
}

# Action handler: Show available commands (mirrors :help in the REPL)
function _forge_action_help() {
    echo
    $_WISSETTY_BIN list command
}

# Helper function to handle conversation commands that require an active conversation
function _forge_handle_conversation_command() {
    local subcommand="$1"
    shift  # Remove first argument, remaining args become extra parameters
    
    echo
    
    # Check if WISSETTY_CONVERSATION_ID is set
    if [[ -z "$_WISSETTY_CONVERSATION_ID" ]]; then
        _forge_log error "No active conversation. Start a conversation first or use :conversation to see existing ones"
        return 0
    fi
    
    # Execute the conversation command with conversation ID and any extra arguments
    _forge_exec conversation "$subcommand" "$_WISSETTY_CONVERSATION_ID" "$@"
}
