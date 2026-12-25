#!/usr/bin/env zsh

# Enable prompt substitution for RPROMPT
setopt PROMPT_SUBST

# Model and agent info with token count
# Fully formatted output directly from Rust
# Returns ZSH-formatted string ready for use in RPROMPT
function _forge_prompt_info() {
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

# Right prompt: agent and model with token count (uses single wissetty prompt command)
# Set RPROMPT if empty, otherwise append to existing value. The original forge
# theme uses the same function name, so its prompt entry is reused.
if [[ "$RPROMPT" != *_forge_prompt_info* ]]; then
    RPROMPT='$(_forge_prompt_info)'"${RPROMPT:+ ${RPROMPT}}"
fi
