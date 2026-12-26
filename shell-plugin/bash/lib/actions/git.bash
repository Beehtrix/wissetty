#!/usr/bin/env bash

# Git integration action handlers

# Runs `wissetty commit` and prints the message it returns
# Usage: _wissetty_commit <additional context> [--preview]
_wissetty_commit() {
    local additional_context="$1"
    shift
    # Force color output even when not connected to a terminal
    # FORCE_COLOR: for indicatif spinner colors
    # CLICOLOR_FORCE: for colored crate text colors
    if [[ -n "$additional_context" ]]; then
        set -- "$@" --max-diff "$_WISSETTY_MAX_COMMIT_DIFF" "$additional_context"
    else
        set -- "$@" --max-diff "$_WISSETTY_MAX_COMMIT_DIFF"
    fi
    FORCE_COLOR=true CLICOLOR_FORCE=1 command "$_WISSETTY_BIN" commit "$@"
}

# Action handler: Directly commit changes with AI-generated message
# Usage: :commit [additional context]
_wissetty_action_commit() {
    local commit_message
    commit_message="$(_wissetty_commit "$1")"
}

# Action handler: Previews AI-generated commit message
# Usage: :commit-preview [additional context]
_wissetty_action_commit_preview() {
    local commit_message quoted="'\\''" options="-m"
    commit_message="$(_wissetty_commit "$1" --preview)"
    [[ -n "$commit_message" ]] || return 0

    # No staged changes: commit all tracked changes with -a flag
    if command git diff --staged --quiet; then
        options="-am"
    fi
    _WISSETTY_PREFILL="git commit $options '${commit_message//\'/"$quoted"}'"
}
