#!/usr/bin/env zsh

# MCP server action handlers

# The MCP commands are an experiment. Tells whether the name is one of them and
# the program does not list it, because the experiment is off.
function _forge_mcp_is_off() {
    [[ "$1" == mcp || "$1" == mcp-* ]] || return 1
    # The setting may have changed since the list was loaded
    _WISSETTY_COMMANDS=""
    ! _forge_get_commands | grep -qE "^$1 +COMMAND"
}

# Runs an `mcp` command on a server picked from a list. The remaining arguments
# go to the picker.
function _forge_mcp_with_server() {
    local command="$1" query="$2"
    shift 2
    echo

    local name
    name=$(_forge_select_with_query "$query" mcp "$@")

    if [[ -n "$name" ]]; then
        _forge_exec_interactive mcp "$command" -- "$name"
    fi
}

# Action handler: List the MCP servers
function _forge_action_mcp() {
    echo
    _forge_exec_interactive mcp list
}

# Action handler: Show the settings and the error of an MCP server
function _forge_action_mcp_show() {
    _forge_mcp_with_server show "$1"
}

# Action handler: Sign in to an MCP server
function _forge_action_mcp_login() {
    _forge_mcp_with_server login "$1" --remote
}

# Action handler: Remove the credentials of an MCP server
function _forge_action_mcp_logout() {
    _forge_mcp_with_server logout "$1" --remote
}

# Action handler: Read the MCP servers and tools again
function _forge_action_mcp_reload() {
    echo
    # The reload only drops the stored tools, the list loads them
    _forge_exec_interactive mcp reload && _forge_exec_interactive mcp list
}

# Action handler: Open a file with MCP servers in an editor
function _forge_action_mcp_edit() {
    echo
    _forge_exec_interactive mcp edit
}

# Action handler: Turn the MCP servers of the user on or off
function _forge_action_mcp_toggle() {
    echo
    _forge_exec_interactive mcp toggle
}
