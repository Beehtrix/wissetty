#!/usr/bin/env bash

# Pickers for :commands and @files

# Tells whether a picker fits the text before the cursor in _WISSETTY_LEFT
_wissetty_has_picker() {
    [[ "${_WISSETTY_LEFT##* }" == @* || "$_WISSETTY_LEFT" =~ $_WISSETTY_COMMAND_PREFIX_PATTERN ]]
}

# Opens the picker that fits the text before the cursor and sets
# _WISSETTY_LEFT and _WISSETTY_RIGHT to the new line. Fails when no picker fits.
_wissetty_complete() {
    local word="${_WISSETTY_LEFT##* }" selected

    # Files and directories
    if [[ "$word" == @* ]]; then
        selected="$(_wissetty_select_with_query "${word#@}" file)"
        if [[ -n "$selected" ]]; then
            _WISSETTY_LEFT="${_WISSETTY_LEFT%"$word"}@[$selected]"
        fi
        return 0
    fi

    # Commands
    if [[ "$_WISSETTY_LEFT" =~ $_WISSETTY_COMMAND_PREFIX_PATTERN ]]; then
        selected="$(_wissetty_select_with_query "${_WISSETTY_LEFT#:}" command)"
        if [[ -n "$selected" ]]; then
            _WISSETTY_LEFT=":$selected "
            _WISSETTY_RIGHT=""
        fi
        return 0
    fi

    return 1
}

# Tab handler for Readline. When no picker fits, the completion of Bash runs
# next. Readline lists the candidates only if its completion was called twice in
# a row, and this function is in between, so an unchanged line asks for the list.
_wissetty_on_tab() {
    local state="$READLINE_LINE|$READLINE_POINT" next=complete
    if [[ $_WISSETTY_AT_PROMPT == 1 ]]; then
        _wissetty_split_line
        if _wissetty_complete; then
            _wissetty_set_line "$_WISSETTY_LEFT" "$_WISSETTY_RIGHT"
            next='""'
        fi
    fi
    if [[ "$next" == complete && "$state" == "$_WISSETTY_TAB_STATE" ]]; then
        next=possible-completions
    fi
    _WISSETTY_TAB_STATE="$state"
    if [[ "$next" != "$_WISSETTY_TAB_NEXT" ]]; then
        _WISSETTY_TAB_NEXT="$next"
        _wissetty_bind_sequence u "$next"
    fi
}

_WISSETTY_TAB_STATE=""
_WISSETTY_TAB_NEXT=complete
