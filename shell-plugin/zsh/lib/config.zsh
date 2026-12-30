#!/usr/bin/env zsh

# Configuration variables for wissetty plugin
# `typeset -g` keeps them when a plugin manager loads the plugin inside a function
# (zinit, zsh-defer).

# Every public WISSETTY_* variable falls back to its FORGE_* name from before
# the rename. FORGE_BIN only counts when it points to a wissetty binary, since
# it may still be set for the original forge.
typeset -gh _WISSETTY_BIN="${WISSETTY_BIN:-wissetty}"
if [[ -z "$WISSETTY_BIN" && "${FORGE_BIN:t}" == wissetty* ]]; then
    _WISSETTY_BIN="$FORGE_BIN"
fi
typeset -gh _WISSETTY_CONVERSATION_PATTERN=":"
typeset -gh _WISSETTY_MAX_COMMIT_DIFF="${WISSETTY_MAX_COMMIT_DIFF:-${FORGE_MAX_COMMIT_DIFF:-100000}}"

typeset -gh _WISSETTY_COMMANDS=""

# Hidden variables to be used only via the ForgeCLI
typeset -gh _WISSETTY_CONVERSATION_ID
typeset -gh _WISSETTY_ACTIVE_AGENT

# Previous conversation ID for :conversation - (like cd -)
typeset -gh _WISSETTY_PREVIOUS_CONVERSATION_ID

# Session-scoped model and provider overrides (set via :model / :m).
# When non-empty, these are exported as WISSETTY_SESSION__MODEL_ID and
# WISSETTY_SESSION__PROVIDER_ID for every wissetty invocation.
typeset -gh _WISSETTY_SESSION_MODEL
typeset -gh _WISSETTY_SESSION_PROVIDER

# Session-scoped reasoning effort override (set via :reasoning-effort / :re).
# When non-empty, exported as WISSETTY_REASONING__EFFORT for every wissetty invocation.
typeset -gh _WISSETTY_SESSION_REASONING_EFFORT

# Terminal context capture settings
# Master switch for terminal context capture (preexec/precmd hooks)
typeset -gh _WISSETTY_TERM="${WISSETTY_TERM:-${FORGE_TERM:-true}}"
# Maximum number of commands to keep in the ring buffer (metadata: cmd + exit code)
typeset -gh _WISSETTY_TERM_MAX_COMMANDS="${WISSETTY_TERM_MAX_COMMANDS:-${FORGE_TERM_MAX_COMMANDS:-5}}"
# OSC 133 semantic prompt marker emission: "auto", "on", or "off"
typeset -gh _WISSETTY_TERM_OSC133="${WISSETTY_TERM_OSC133:-${FORGE_TERM_OSC133:-auto}}"
# Whether `:` prompts send the last lines of the tmux pane: "tmux" or "off"
typeset -gh _WISSETTY_TERM_OUTPUT=off
[[ "$_WISSETTY_TERM" == "true" && "$WISSETTY_TERM_OUTPUT" == "tmux" ]] && _WISSETTY_TERM_OUTPUT=tmux
# Ring buffer arrays for context capture. ZSH 5.0 cannot declare and fill an
# array in one command.
typeset -gha _WISSETTY_TERM_COMMANDS _WISSETTY_TERM_EXIT_CODES _WISSETTY_TERM_TIMESTAMPS
_WISSETTY_TERM_COMMANDS=()
_WISSETTY_TERM_EXIT_CODES=()
_WISSETTY_TERM_TIMESTAMPS=()

# Placeholders of long pastes and their texts. They are kept until the shell
# ends, because a line can come back after other prompts.
typeset -gha _WISSETTY_PASTES _WISSETTY_PASTE_TEXTS
_WISSETTY_PASTES=()
_WISSETTY_PASTE_TEXTS=()
# How a placeholder starts. Its blanks are no-break spaces.
typeset -gh _WISSETTY_PASTE_START=$'[Pasted\xc2\xa0text\xc2\xa0#'
