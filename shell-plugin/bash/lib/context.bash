#!/usr/bin/env bash

# Terminal context capture for the wissetty plugin
#
# 1. A ring buffer of recent commands with exit codes and start times. The text
#    always comes from the Bash history, so a command that the user keeps out of
#    the history is not recorded.
# 2. OSC 133 semantic markers for terminals that support them.

_WISSETTY_TYPED_LINE=""
_WISSETTY_TYPED_COUNT=0
_WISSETTY_TYPED_TIME=""
_WISSETTY_HISTORY_NUMBER=""

# Determines once per session whether OSC 133 markers are emitted. Detection is
# conservative to avoid garbled output in unknown terminals.
_wissetty_osc133_detect() {
    _WISSETTY_TERM_OSC133_ACTIVE=0
    case "$_WISSETTY_TERM_OSC133" in
        on) _WISSETTY_TERM_OSC133_ACTIVE=1 ;;
        auto)
            if [[ -n "${KITTY_PID-}" || "${TERM-}" == foot* ]]; then
                _WISSETTY_TERM_OSC133_ACTIVE=1
            fi
            case "${TERM_PROGRAM-}" in
                WezTerm | iTerm.app | vscode | WarpTerminal | ghostty) _WISSETTY_TERM_OSC133_ACTIVE=1 ;;
            esac
            ;;
    esac
}

# Emits an OSC 133 marker if the terminal supports it.
# Usage: _wissetty_osc133_emit "A"  or  _wissetty_osc133_emit "D;0"
_wissetty_osc133_emit() {
    [[ "$_WISSETTY_TERM_OSC133_ACTIVE" == 1 ]] || return 0
    printf '\e]133;%s\a' "$1"
}

# Reads the newest history entry into _WISSETTY_ENTRY_NUMBER and
# _WISSETTY_ENTRY_TEXT
_wissetty_read_history() {
    local entry pattern='^ *([0-9]+)[* ] (.*)$'
    _WISSETTY_ENTRY_NUMBER="" _WISSETTY_ENTRY_TEXT=""
    entry="$(HISTTIMEFORMAT='' builtin history 1 2>/dev/null)"
    if [[ "$entry" =~ $pattern ]]; then
        _WISSETTY_ENTRY_NUMBER="${BASH_REMATCH[1]}"
        _WISSETTY_ENTRY_TEXT="${BASH_REMATCH[2]}"
    fi
}

# Notes a line that was submitted to Bash. Called by the Enter handler, also
# for the continuation lines of a command.
_wissetty_context_typed() {
    if [[ "$1" == first ]]; then
        _WISSETTY_TYPED_LINE="$READLINE_LINE"
        _WISSETTY_TYPED_COUNT=1
        printf -v _WISSETTY_TYPED_TIME '%(%s)T' -1
    else
        _WISSETTY_TYPED_COUNT=$((_WISSETTY_TYPED_COUNT + 1))
    fi
}

# Records the command that has just finished with status $1.
#
# The history must have grown by exactly one entry since the last prompt.
# Otherwise the newest entry may be an older command, and the text would not
# belong to the command that ran.
_wissetty_context_record() {
    [[ "$_WISSETTY_TERM" == "true" && $_WISSETTY_TYPED_COUNT -gt 0 && -n "$_WISSETTY_TYPED_LINE" ]] || return 0
    [[ -n "$_WISSETTY_HISTORY_NUMBER" ]] || return 0
    _wissetty_read_history
    [[ "$_WISSETTY_ENTRY_NUMBER" == "$((_WISSETTY_HISTORY_NUMBER + 1))" ]] || return 0
    if [[ $_WISSETTY_TYPED_COUNT -eq 1 ]]; then
        [[ "$_WISSETTY_ENTRY_TEXT" == "$_WISSETTY_TYPED_LINE" ]] || return 0
    else
        [[ "$_WISSETTY_ENTRY_TEXT" == "$_WISSETTY_TYPED_LINE"* ]] || return 0
    fi

    _wissetty_context_add "$_WISSETTY_ENTRY_TEXT" "$1"
}

# Adds command $1 with status $2 to the ring buffer
_wissetty_context_add() {
    _WISSETTY_TERM_COMMANDS+=("$1")
    _WISSETTY_TERM_EXIT_CODES+=("$2")
    _WISSETTY_TERM_TIMESTAMPS+=("$_WISSETTY_TYPED_TIME")

    # Trim the ring buffer to its maximum size
    local excess=$((${#_WISSETTY_TERM_COMMANDS[@]} - _WISSETTY_TERM_MAX_COMMANDS))
    if ((excess > 0)); then
        _WISSETTY_TERM_COMMANDS=("${_WISSETTY_TERM_COMMANDS[@]:excess}")
        _WISSETTY_TERM_EXIT_CODES=("${_WISSETTY_TERM_EXIT_CODES[@]:excess}")
        _WISSETTY_TERM_TIMESTAMPS=("${_WISSETTY_TERM_TIMESTAMPS[@]:excess}")
    fi
}

# Remembers the newest history entry before the next command is typed. Runs
# after the hooks of the user, because they may reload the history.
_wissetty_context_mark() {
    _WISSETTY_TYPED_LINE=""
    _WISSETTY_TYPED_COUNT=0
    if [[ "$_WISSETTY_TERM" == "true" ]]; then
        _wissetty_read_history
        _WISSETTY_HISTORY_NUMBER="${_WISSETTY_ENTRY_NUMBER:-0}"
    fi
}
