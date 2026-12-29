#!/usr/bin/env zsh

# Status of the current session for the prompt. The generated theme contains
# this file too, so that it works without the plugin.

# Public: prints agent, model and token usage with ZSH prompt markup, fully
# formatted by wissetty
function wissetty_prompt_info() {
    local forge_bin="${_WISSETTY_BIN:-${WISSETTY_BIN:-wissetty}}"

    # Get fully formatted prompt from wissetty (single command).
    # Pass session model/provider as CLI flags when set so the rprompt
    # reflects the active session override rather than global config.
    local -a forge_cmd
    forge_cmd=("$forge_bin")
    forge_cmd+=(zsh rprompt)
    [[ -n "$_WISSETTY_SESSION_MODEL" ]] && local -x WISSETTY_SESSION__MODEL_ID="$_WISSETTY_SESSION_MODEL"
    [[ -n "$_WISSETTY_SESSION_PROVIDER" ]] && local -x WISSETTY_SESSION__PROVIDER_ID="$_WISSETTY_SESSION_PROVIDER"
    [[ -n "$_WISSETTY_SESSION_REASONING_EFFORT" ]] && local -x WISSETTY_REASONING__EFFORT="$_WISSETTY_SESSION_REASONING_EFFORT"
    _WISSETTY_CONVERSATION_ID=$_WISSETTY_CONVERSATION_ID _WISSETTY_ACTIVE_AGENT=$_WISSETTY_ACTIVE_AGENT COLUMNS=$COLUMNS "${forge_cmd[@]}" 2>/dev/null
}

# Name from before wissetty_prompt_info, which prompts of users still call
function _forge_prompt_info() {
    wissetty_prompt_info
}

# Powerlevel10k segment "wissetty". Powerlevel10k replaces RPROMPT, so the user
# adds the segment to its list of elements instead. It builds segments only
# before a new command line, which a `:` command does not start. The segment
# therefore shows a variable that forge-accept-line updates.
function prompt_wissetty() {
    _forge_update_p10k_status
    p10k segment -e -c '$_WISSETTY_P10K_STATUS' -t '$_WISSETTY_P10K_STATUS'
}

function _forge_update_p10k_status() {
    typeset -gh _WISSETTY_P10K_STATUS="$(wissetty_prompt_info)"
    _WISSETTY_P10K_STATUS="${_WISSETTY_P10K_STATUS# }"
}
