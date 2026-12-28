#!/usr/bin/env bash

# Core utility functions for the wissetty plugin

# Lazy loader for the commands cache
_wissetty_load_commands() {
    if [[ -z "$_WISSETTY_COMMANDS" ]]; then
        _WISSETTY_COMMANDS="$(CLICOLOR_FORCE=0 command "$_WISSETTY_BIN" list commands --porcelain 2>/dev/null)"
    fi
}

# Exports the session overrides. Call it only in a subshell, so that they reach
# the child process and not the shell of the user.
_wissetty_export_session() {
    if [[ -n "$_WISSETTY_SESSION_MODEL" ]]; then
        export WISSETTY_SESSION__MODEL_ID="$_WISSETTY_SESSION_MODEL"
    fi
    if [[ -n "$_WISSETTY_SESSION_PROVIDER" ]]; then
        export WISSETTY_SESSION__PROVIDER_ID="$_WISSETTY_SESSION_PROVIDER"
    fi
    if [[ -n "$_WISSETTY_SESSION_REASONING_EFFORT" ]]; then
        export WISSETTY_REASONING__EFFORT="$_WISSETTY_SESSION_REASONING_EFFORT"
    fi
}

# Exports the terminal context as lists separated by the ASCII Unit Separator
# (\x1F), because commands may contain colons and newlines. Call it only in a
# subshell. Arrays cannot be exported, so they are replaced by plain variables.
_wissetty_export_context() {
    [[ "$_WISSETTY_TERM" == "true" && ${#_WISSETTY_TERM_COMMANDS[@]} -gt 0 ]] || return 0
    local IFS=$'\x1f'
    local commands="${_WISSETTY_TERM_COMMANDS[*]}"
    local exit_codes="${_WISSETTY_TERM_EXIT_CODES[*]}"
    local timestamps="${_WISSETTY_TERM_TIMESTAMPS[*]}"
    unset _WISSETTY_TERM_COMMANDS _WISSETTY_TERM_EXIT_CODES _WISSETTY_TERM_TIMESTAMPS
    export _WISSETTY_TERM_COMMANDS="$commands"
    export _WISSETTY_TERM_EXIT_CODES="$exit_codes"
    export _WISSETTY_TERM_TIMESTAMPS="$timestamps"
}

# Runs wissetty with the active agent, the terminal context and the session
# overrides
_wissetty_exec() {
    (
        _wissetty_export_session
        _wissetty_export_context
        exec "$_WISSETTY_BIN" --agent "${_WISSETTY_ACTIVE_AGENT:-wissetty}" "$@"
    )
}

# Like _wissetty_exec but connected to the terminal, for interactive prompts.
# Do NOT use inside $(...) command substitutions.
_wissetty_exec_interactive() {
    # The program itself reads the tmux pane
    _WISSETTY_TERM_OUTPUT="$_WISSETTY_TERM_OUTPUT" _wissetty_exec "$@" </dev/tty >/dev/tty
}

# Opens a picker and prints the selection
_wissetty_select() {
    (
        _wissetty_export_session
        _wissetty_select_global "$@"
    )
}

# Like _wissetty_select but ignores the session overrides
_wissetty_select_global() {
    CLICOLOR_FORCE=0 command "$_WISSETTY_BIN" select "$@" </dev/tty 2>/dev/tty
}

_wissetty_select_with_query() {
    local query="$1"
    shift
    if [[ -n "$query" ]]; then
        _wissetty_select "$@" --query "$query"
    else
        _wissetty_select "$@"
    fi
}

_wissetty_select_with_query_global() {
    local query="$1"
    shift
    if [[ -n "$query" ]]; then
        _wissetty_select_global "$@" --query "$query"
    else
        _wissetty_select_global "$@"
    fi
}

# Splits the output of the model picker into _WISSETTY_PICKED_MODEL and
# _WISSETTY_PICKED_PROVIDER. Fails when nothing was selected.
_wissetty_split_model_pair() {
    local -a lines=()
    [[ -n "$1" ]] || return 1
    mapfile -t lines <<<"$1"
    [[ ${#lines[@]} -ge 2 ]] || return 1
    _WISSETTY_PICKED_MODEL="${lines[0]}"
    _WISSETTY_PICKED_PROVIDER="${lines[1]}"
}

_wissetty_select_model_pair() {
    local result
    result="$(_wissetty_select_with_query "$1" model)"
    _wissetty_split_model_pair "$result"
}

_wissetty_select_model_pair_global() {
    local result
    result="$(_wissetty_select_with_query_global "$1" model)"
    _wissetty_split_model_pair "$result"
}

# Runs the editor of the user on a file. The setting may contain arguments and
# quoted paths, so a shell has to read it. The file is a separate argument and
# never part of the evaluated text.
_wissetty_open_editor() {
    local editor="${WISSETTY_EDITOR:-${FORGE_EDITOR:-${EDITOR:-nano}}}"
    local editor_status
    command sh -c "$editor \"\$1\"" sh "$1" </dev/tty >/dev/tty 2>&1
    editor_status=$?
    if [[ $editor_status -eq 127 ]]; then
        _wissetty_log error "Editor not found: $editor (set WISSETTY_EDITOR or EDITOR)"
    elif [[ $editor_status -ne 0 ]]; then
        _wissetty_log error "Editor exited with error code $editor_status"
    fi
    return $editor_status
}

# Splits the edited line at the cursor into _WISSETTY_LEFT and _WISSETTY_RIGHT.
# Bash 4.4 counts the cursor position in bytes, later versions in characters.
_wissetty_split_line() {
    if ((BASH_VERSINFO[0] < 5)); then
        local LC_ALL=C
    fi
    _WISSETTY_LEFT="${READLINE_LINE:0:READLINE_POINT}"
    _WISSETTY_RIGHT="${READLINE_LINE:READLINE_POINT}"
}

# Replaces the edited line with $1 and $2 and puts the cursor between them
_wissetty_set_line() {
    if ((BASH_VERSINFO[0] < 5)); then
        local LC_ALL=C
    fi
    READLINE_LINE="$1$2"
    READLINE_POINT=${#1}
}

# Prints a message formatted by log level
# Usage: _wissetty_log <error|info|success|warning|debug> <message>
# Color scheme matches crates/forge_main/src/title_display.rs
_wissetty_log() {
    local icon="⏺" icon_color text_color timestamp
    case "$1" in
        error) icon_color=$'\e[31m' text_color=$'\e[31m' ;;
        info) icon_color=$'\e[37m' text_color=$'\e[37m' ;;
        success) icon_color=$'\e[33m' text_color=$'\e[37m' ;;
        warning) icon="⚠️" icon_color=$'\e[93m' text_color=$'\e[93m' ;;
        *) icon_color=$'\e[36m' text_color=$'\e[90m' ;;
    esac
    printf -v timestamp '%(%H:%M:%S)T' -1
    # A reset inside the message returns to the color of the message
    local message="${2//"$_WISSETTY_RESET"/$_WISSETTY_RESET$text_color}"
    printf '%s\n' "$icon_color$icon$_WISSETTY_RESET $_WISSETTY_GRAY[$timestamp]$_WISSETTY_RESET $text_color$message$_WISSETTY_RESET"
}
