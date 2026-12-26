#!/usr/bin/env bash

# Editor and command suggestion action handlers

# Action handler: Open external editor for command composition
_wissetty_action_editor() {
    local initial_text="$1" directory=".wissetty" file content editor_status

    # Git-like naming, in the directory of the project
    file="$directory/WISSETTY_EDITMSG.md"
    if [[ ! -d "$directory" ]] && ! command mkdir -p "$directory"; then
        _wissetty_log error "Failed to create .wissetty directory"
        return 1
    fi
    # Keep the text when the editor fails
    if [[ -n "$initial_text" ]]; then
        _wissetty_prefill_line "$initial_text"
    fi
    # Written even without text, since an interrupted edit may have left a file
    if ! printf '%s' "${initial_text:+$initial_text$'\n'}" >|"$file"; then
        _wissetty_log error "Failed to create temporary file"
        return 1
    fi

    _wissetty_open_editor "$file"
    editor_status=$?
    content="$(<"$file")"
    command rm -f "$file"
    [[ $editor_status -eq 0 ]] || return 1

    content="${content//$'\r'/}"
    if [[ -z "$content" ]]; then
        _WISSETTY_PREFILL=""
        _wissetty_log info "Editor closed with no content"
        return 0
    fi
    _wissetty_prefill_line "$content"
}

# Places a text for wissetty in the next prompt line. The editor keys open a
# whole line, which may already be a command.
_wissetty_prefill_line() {
    if [[ "$1" =~ $_WISSETTY_LINE_PATTERN ]]; then
        _WISSETTY_PREFILL="$1"
    else
        _WISSETTY_PREFILL=": $1"
    fi
}

# Action handler: Generate shell command from natural language
# Usage: :suggest <description>
_wissetty_action_suggest() {
    local generated_command

    if [[ -z "$1" ]]; then
        _wissetty_log error "Please provide a command description"
        return 0
    fi

    generated_command="$(FORCE_COLOR=true CLICOLOR_FORCE=1 _wissetty_exec suggest "$1")"
    if [[ -n "$generated_command" ]]; then
        _WISSETTY_PREFILL="$generated_command"
    else
        _wissetty_log error "Failed to generate command"
    fi
}
