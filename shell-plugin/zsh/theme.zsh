#!/usr/bin/env zsh

# Enable prompt substitution for RPROMPT
setopt PROMPT_SUBST

# Right prompt: agent and model with token count (uses single wissetty prompt command)
# Set RPROMPT if empty, otherwise append to existing value. The original forge
# theme uses the same function name, so its prompt entry is reused. The function
# comes from lib/prompt.zsh, which is also part of the generated theme.
if [[ "$WISSETTY_PROMPT_LAYOUT" != off && "$RPROMPT" != *_forge_prompt_info* ]]; then
    RPROMPT='$(_forge_prompt_info)'"${RPROMPT:+ ${RPROMPT}}"
fi

# Moves the input to a line of its own, with "❯" in front of it. A prompt that
# has several lines already keeps its layout.
function _forge_split_prompt() {
    emulate -L zsh
    setopt prompt_subst extended_glob
    [[ "$WISSETTY_PROMPT_LAYOUT" != (inline|off) ]] || return 0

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
