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

# Moves the input to a line of its own, with "❯" in front of it. A prompt that
# has several lines already keeps its layout.
function _forge_split_prompt() {
    emulate -L zsh
    setopt prompt_subst extended_glob
    [[ "$WISSETTY_PROMPT_LAYOUT" != inline ]] || return 0

    # Empty lines at the start do not count
    local body="${PROMPT##$'\n'#}"
    local start="${PROMPT%"$body"}"
    # A prompt such as '$(starship prompt)' shows its lines only when expanded
    local shown="${(%%)body}"
    [[ "${shown##$'\n'#}" != *$'\n'* ]] || return 0

    local sign='❯'
    # A locale without UTF-8 cannot show the sign
    (( ${#sign} == 1 )) || sign='%%'

    # Take the sign off the end, but keep color codes that follow it
    local rest="$body" codes="" last
    while [[ "$rest" == (#b)(*)([[:space:]]|%[bfksuFK]|%[FK]\{[^\}]#\}|%\{[^%]#%\}) ]]; do
        # The longest match for the text in front leaves the shortest code
        rest="$match[1]" codes="$match[2]$codes"
    done
    for last in '%#' '%%' '%(!.#.$)' '%(!.#.%%)' '%(#.#.$)' '%(#.#.%%)' '$' '#' '>' '❯'; do
        # "%>>" ends a truncation and is not a sign
        if [[ "$rest" == *"$last" && "$rest" != *'%>>' ]]; then
            body="${rest%"$last"}$codes"
            break
        fi
    done
    body="${body%%[[:space:]]#}"
    [[ -z "$body" ]] || body+=$'\n'
    # Root keeps "#" as a warning
    PROMPT="$start$body%(!.#.$sign) "
}
_forge_split_prompt
