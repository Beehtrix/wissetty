#!/usr/bin/env zsh

# Core utility functions for wissetty plugin

# Lazy loader for commands cache
# Loads the commands list only when first needed, avoiding startup cost
function _forge_get_commands() {
    if [[ -z "$_WISSETTY_COMMANDS" ]]; then
        _WISSETTY_COMMANDS="$(CLICOLOR_FORCE=0 $_WISSETTY_BIN list commands --porcelain 2>/dev/null)"
    fi
    echo "$_WISSETTY_COMMANDS"
}

# Helper function to execute wissetty commands consistently
# This ensures proper handling of special characters and consistent output
function _forge_exec() {
    local agent_id="${_WISSETTY_ACTIVE_AGENT:-wissetty}"
    local -a cmd
    cmd=($_WISSETTY_BIN --agent "$agent_id")

    # Expose terminal context arrays as US-separated (\x1F) env vars so that
    # the Rust TerminalContextService can read them via get_env_var.
    # ASCII Unit Separator (\x1F) is used instead of `:` because commands
    # can legitimately contain colons (URLs, port mappings, paths, etc.).
    # Use `local -x` so the variables are exported only to the child wissetty
    # process and do not leak into the caller's shell environment.
    if [[ "$_WISSETTY_TERM" == "true" && ${#_WISSETTY_TERM_COMMANDS} -gt 0 ]]; then
        # Join the ring-buffer arrays with the ASCII Unit Separator (\x1F).
        # We use IFS-based joining ("${arr[*]}") rather than ${(j.SEP.)arr} because
        # zsh does NOT expand $'...' ANSI-C escapes inside parameter expansion flags.
        local _old_ifs="$IFS" _sep=$'\x1f'
        IFS="$_sep"
        local -x _WISSETTY_TERM_COMMANDS="${_WISSETTY_TERM_COMMANDS[*]}"
        local -x _WISSETTY_TERM_EXIT_CODES="${_WISSETTY_TERM_EXIT_CODES[*]}"
        local -x _WISSETTY_TERM_TIMESTAMPS="${_WISSETTY_TERM_TIMESTAMPS[*]}"
        IFS="$_old_ifs"
    fi

    cmd+=("$@")
    [[ -n "$_WISSETTY_SESSION_MODEL" ]] && local -x WISSETTY_SESSION__MODEL_ID="$_WISSETTY_SESSION_MODEL"
    [[ -n "$_WISSETTY_SESSION_PROVIDER" ]] && local -x WISSETTY_SESSION__PROVIDER_ID="$_WISSETTY_SESSION_PROVIDER"
    [[ -n "$_WISSETTY_SESSION_REASONING_EFFORT" ]] && local -x WISSETTY_REASONING__EFFORT="$_WISSETTY_SESSION_REASONING_EFFORT"
    "${cmd[@]}"
}

# Like _forge_exec but connects stdin/stdout to /dev/tty so that interactive
# prompts (rustyline, nucleo-picker, etc.) work correctly when wissetty is launched as a
# child of a ZLE widget. ZLE owns the terminal and replaces the process's
# stdin/stdout with its own pipes, so without this redirect any readline
# library would see a non-tty stdin and return EOF immediately.
# Do NOT use inside $(...) command substitutions - use _forge_exec instead.
function _forge_exec_interactive() {
    local agent_id="${_WISSETTY_ACTIVE_AGENT:-wissetty}"
    local -a cmd
    cmd=($_WISSETTY_BIN --agent "$agent_id")

    # Expose terminal context arrays as US-separated (\x1F) env vars so that
    # the Rust TerminalContextService can read them via get_env_var.
    # ASCII Unit Separator (\x1F) is used instead of `:` because commands
    # can legitimately contain colons (URLs, port mappings, paths, etc.).
    # Use `local -x` so the variables are exported only for the duration of
    # this function call (i.e. inherited by the child wissetty process) and do
    # not leak into the caller's shell environment.
    if [[ "$_WISSETTY_TERM" == "true" && ${#_WISSETTY_TERM_COMMANDS} -gt 0 ]]; then
        local _old_ifs="$IFS" _sep=$'\x1f'
        IFS="$_sep"
        local -x _WISSETTY_TERM_COMMANDS="${_WISSETTY_TERM_COMMANDS[*]}"
        local -x _WISSETTY_TERM_EXIT_CODES="${_WISSETTY_TERM_EXIT_CODES[*]}"
        local -x _WISSETTY_TERM_TIMESTAMPS="${_WISSETTY_TERM_TIMESTAMPS[*]}"
        IFS="$_old_ifs"
    fi

    cmd+=("$@")
    [[ -n "$_WISSETTY_SESSION_MODEL" ]] && local -x WISSETTY_SESSION__MODEL_ID="$_WISSETTY_SESSION_MODEL"
    [[ -n "$_WISSETTY_SESSION_PROVIDER" ]] && local -x WISSETTY_SESSION__PROVIDER_ID="$_WISSETTY_SESSION_PROVIDER"
    [[ -n "$_WISSETTY_SESSION_REASONING_EFFORT" ]] && local -x WISSETTY_REASONING__EFFORT="$_WISSETTY_SESSION_REASONING_EFFORT"
    # The program itself reads the tmux pane
    local -x _WISSETTY_TERM_OUTPUT="$_WISSETTY_TERM_OUTPUT"
    "${cmd[@]}" </dev/tty >/dev/tty
}

function _forge_select() {
    [[ -n "$_WISSETTY_SESSION_MODEL" ]] && local -x WISSETTY_SESSION__MODEL_ID="$_WISSETTY_SESSION_MODEL"
    [[ -n "$_WISSETTY_SESSION_PROVIDER" ]] && local -x WISSETTY_SESSION__PROVIDER_ID="$_WISSETTY_SESSION_PROVIDER"
    [[ -n "$_WISSETTY_SESSION_REASONING_EFFORT" ]] && local -x WISSETTY_REASONING__EFFORT="$_WISSETTY_SESSION_REASONING_EFFORT"
    CLICOLOR_FORCE=0 $_WISSETTY_BIN select "$@" </dev/tty 2>/dev/tty
}

function _forge_select_global() {
    CLICOLOR_FORCE=0 $_WISSETTY_BIN select "$@" </dev/tty 2>/dev/tty
}

function _forge_select_with_query() {
    local query="$1"
    shift

    if [[ -n "$query" ]]; then
        _forge_select "$@" --query "$query"
    else
        _forge_select "$@"
    fi
}

function _forge_select_with_query_global() {
    local query="$1"
    shift

    if [[ -n "$query" ]]; then
        _forge_select_global "$@" --query "$query"
    else
        _forge_select_global "$@"
    fi
}

function _forge_select_model_pair() {
    local result
    result=$(_forge_select_with_query "$1" model)

    if [[ -z "$result" ]]; then
        reply=()
        return 1
    fi

    reply=("${(@f)result}")
    [[ ${#reply[@]} -ge 2 ]]
}

function _forge_select_model_pair_global() {
    local result
    result=$(_forge_select_with_query_global "$1" model)

    if [[ -z "$result" ]]; then
        reply=()
        return 1
    fi

    reply=("${(@f)result}")
    [[ ${#reply[@]} -ge 2 ]]
}

# Tells ZLE that an action is about to print below the command line. Call it once
# before the action. ZLE then draws a new prompt below the output when the widget
# ends. Actions must not call `zle reset-prompt`: it moves up by the height of the
# prompt and erases the last lines of the output.
function _forge_begin_output() {
    zle -I
    # `zle -I` moves to a new line, but actions start with their own `echo`
    print -n '\e[A'
}

# Clears the command line
function _forge_reset() {
    BUFFER=""
    CURSOR=0
}

# Helper function to print messages with consistent formatting based on log level
# Usage: _forge_log <level> <message>
# Levels: error, info, success, warning, debug
# Color scheme matches crates/forge_main/src/title_display.rs
function _forge_log() {
    local level="$1"
    local message="$2"
    local timestamp="\033[90m[$(date '+%H:%M:%S')]\033[0m"
    
    case "$level" in
        error)
            # Category::Error - Red ⏺
            echo "\033[31m⏺\033[0m ${timestamp} \033[31m${message}\033[0m"
            ;;
        info)
            # Category::Info - White ⏺
            echo "\033[37m⏺\033[0m ${timestamp} \033[37m${message}\033[0m"
            ;;
        success)
            # Category::Action/Completion - Yellow ⏺
            echo "\033[33m⏺\033[0m ${timestamp} \033[37m${message}\033[0m"
            ;;
        warning)
            # Category::Warning - Bright yellow ⚠️
            echo "\033[93m⚠️\033[0m ${timestamp} \033[93m${message}\033[0m"
            ;;
        debug)
            # Category::Debug - Cyan ⏺ with dimmed text
            echo "\033[36m⏺\033[0m ${timestamp} \033[90m${message}\033[0m"
            ;;
        *)
            echo "${message}"
            ;;
    esac
}
