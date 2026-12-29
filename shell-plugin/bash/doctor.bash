#!/usr/bin/env bash

# Bash Doctor - Diagnostic tool for the Wissetty shell environment
#
# Starts a new interactive Bash that reads the .bashrc of the user and asks it
# about its state. A second one, started as a login shell, shows whether the
# plugin is loaded there too. Must run in Bash 3.2, which macOS ships.

BOLD=$'\e[1m'
DIM=$'\e[2m'
GREEN=$'\e[0;32m'
RED=$'\e[0;31m'
YELLOW=$'\e[0;33m'
CYAN=$'\e[0;36m'
RESET=$'\e[0m'

# Seconds that a shell may take to start
TIME_LIMIT=10

passed=0
failed=0
warnings=0

print_section() { printf '\n%s\n' "$BOLD$1$RESET"; }

# Usage: print_result <pass|fail|warn|info> <message> [detail]
print_result() {
    case "$1" in
        pass)
            printf '  %s\n' "${GREEN}[OK]$RESET $2"
            passed=$((passed + 1))
            ;;
        fail)
            printf '  %s\n' "${RED}[ERROR]$RESET $2"
            failed=$((failed + 1))
            ;;
        warn)
            printf '  %s\n' "${YELLOW}[WARN]$RESET $2"
            warnings=$((warnings + 1))
            ;;
        info) printf '  %s\n' "$DIM· $2$RESET" ;;
    esac
    if [[ -n "${3-}" ]]; then
        printf '  %s\n' "$DIM· $3$RESET"
    fi
}

# Compares versions. Succeeds if $1 >= $2.
version_gte() {
    local IFS=. i left right
    local -a first second
    read -r -a first <<<"${1#v}"
    read -r -a second <<<"${2#v}"
    for i in 0 1 2; do
        left="${first[i]:-0}" right="${second[i]:-0}"
        left="${left%%[!0-9]*}" right="${right%%[!0-9]*}"
        ((10#${left:-0} > 10#${right:-0})) && return 0
        ((10#${left:-0} < 10#${right:-0})) && return 1
    done
    return 0
}

# Runs inside the new shell and writes `name=value` lines to the report file
PROBE='
{
    printf "plugin=%s\n" "${_WISSETTY_PLUGIN_LOADED-}"
    printf "theme=%s\n" "${_WISSETTY_THEME_LOADED-}"
    printf "hooks=%s" "${PROMPT_COMMAND[*]-}" | command tr "\n" " "
    printf "\n"
    printf "tab=%s\n" "$(builtin bind -p 2>/dev/null | command grep "^\"\\\\C-i\": menu-complete")"
    printf "paste=%s\n" "$(builtin bind -v 2>/dev/null | command grep "enable-bracketed-paste")"
    printf "layout=%s\n" "${WISSETTY_PROMPT_LAYOUT-}"
    shopt -q promptvars && printf "promptvars=on\n"
    printf "blesh=%s\n" "${BLE_VERSION-}"
    printf "binary=%s\n" "$(type -P wissetty)"
    printf "wissetty_editor=%s\n" "${WISSETTY_EDITOR:-${FORGE_EDITOR-}}"
    printf "editor=%s\n" "${EDITOR-}"
    printf "nerd_font=%s\n" "${NERD_FONT-}"
    printf "use_nerd_font=%s\n" "${USE_NERD_FONT-}"
    printf "path=%s\n" "$PATH"
    for name in CONFIG EDITOR BANNER LOG MAX_COMMIT_DIFF TERM TERM_MAX_COMMANDS TERM_OSC133; do
        old="FORGE_$name" new="WISSETTY_$name"
        [[ -n "${!old-}" && -z "${!new-}" ]] && printf "legacy_%s=1\n" "$name"
    done
    printf "complete=1\n"
} >"$_WISSETTY_DOCTOR_REPORT" 2>/dev/null
'

report_dir="$(mktemp -d "${TMPDIR:-/tmp}/wissetty-doctor.XXXXXX")" || exit 1
trap 'rm -rf "$report_dir"' EXIT

# Prints a process and all its descendants
process_tree() {
    ps -A -o pid= -o ppid= | awk -v root="$1" '
        { parent[$1] = $2 }
        END {
            for (pid in parent) {
                for (i = pid; i != root && i > 1; i = parent[i]);
                if (i == root) print pid
            }
        }'
}

# Starts a shell with the probe and waits for it, but not forever: a startup
# file may wait for input or start another program.
# Usage: run_probe <options> <report file>
run_probe() {
    local pid ticks=0
    : >"$2"
    _WISSETTY_DOCTOR_REPORT="$2" "$BASH" "$1" "$PROBE" </dev/null >/dev/null 2>&1 &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if ((ticks >= TIME_LIMIT * 10)); then
            # An interactive shell ignores SIGTERM and does not end the
            # programs that its startup file has started
            kill -KILL $(process_tree "$pid") 2>/dev/null
            break
        fi
        sleep 0.1
        ticks=$((ticks + 1))
    done
    wait "$pid" 2>/dev/null
}

# Prints a value from a report.
# Usage: value <name> [interactive|login]
value() {
    sed -n "s/^$1=//p" "$report_dir/${2:-interactive}" | head -n 1
}

printf '%s\n' "${BOLD}WISSETTY ENVIRONMENT DIAGNOSTICS$RESET"
print_result info "Describes a new shell, not the one that is already running"

run_probe -ic "$report_dir/interactive"
run_probe -lic "$report_dir/login"

print_section "Shell Environment"
if version_gte "$BASH_VERSION" "4.4"; then
    print_result pass "bash: $BASH_VERSION"
else
    print_result fail "bash: $BASH_VERSION" "Version 4.4 or later required"
    if [[ "$(uname)" == "Darwin" ]]; then
        print_result info "Install a current version with: brew install bash"
        print_result info "Then select it as the shell of your terminal"
    fi
fi
print_result info "$BASH"
if [[ -n "${TERM_PROGRAM-}" ]]; then
    print_result pass "Terminal: $TERM_PROGRAM${TERM_PROGRAM_VERSION:+ $TERM_PROGRAM_VERSION}"
elif [[ -n "${TERM-}" ]]; then
    print_result pass "Terminal: $TERM"
else
    print_result info "Terminal: unknown"
fi
if [[ -z "$(value complete)" ]]; then
    print_result fail "A new shell did not get to its prompt" "Check whether ~/.bashrc waits for input or starts another program"
fi

print_section "Wissetty Installation"
binary="$(value binary)"
if [[ -z "$binary" ]]; then
    binary="$(type -P wissetty)"
fi
if [[ -n "$binary" ]]; then
    print_result pass "wissetty: $("$binary" --version 2>/dev/null | awk 'NR == 1 { print $2 }')"
    print_result info "$binary"
else
    print_result fail "Wissetty binary not found in PATH" "Install the wissetty binary and make sure it is in PATH"
fi

print_section "Plugin"
if [[ -n "$(value plugin)" ]]; then
    print_result pass "Wissetty plugin loaded"
    if [[ -z "$(value blesh)" && "$(value hooks)" != *_wissetty_prompt_first* ]]; then
        print_result fail "PROMPT_COMMAND was replaced after the plugin was loaded" "Move the wissetty block to the end of ~/.bashrc"
    fi
else
    print_result fail "Wissetty plugin not loaded" "Run: wissetty bash setup"
    print_result info "Or add to your ~/.bashrc: eval \"\$(wissetty bash plugin)\""
fi

if [[ "$(value paste)" == *" off"* ]]; then
    print_result warn "Bracketed paste is off" "Pasted paths are not attached as files. Add to ~/.inputrc: set enable-bracketed-paste on"
fi
if [[ -n "$(value tab)" && -z "$(value blesh)" ]]; then
    print_result info "Tab is bound to menu-complete, so the pickers for : and @ are on Ctrl+X Tab"
fi

blesh="$(value blesh)"
if [[ -z "$blesh" ]] && grep -q '^[^#]*ble\.sh' "$HOME/.bashrc" 2>/dev/null; then
    print_result info "ble.sh: named in ~/.bashrc, but it starts only in a terminal and not in this check"
    print_result info "To check it, run: echo \"\$BLE_VERSION \$_WISSETTY_BLESH_STATE\""
elif [[ -z "$blesh" ]]; then
    print_result info "ble.sh: not loaded (optional)"
elif version_gte "$blesh" "0.4.0"; then
    print_result pass "ble.sh: $blesh"
else
    print_result warn "ble.sh: $blesh" "Version 0.4 or later required. The wissetty key bindings are off."
fi

print_section "WISSETTY STATUS IN THE PROMPT"
if [[ "$(value layout)" == off ]]; then
    print_result pass "Your own prompt is used (WISSETTY_PROMPT_LAYOUT=off)"
elif [[ -z "$(value theme)" ]]; then
    print_result warn "No theme loaded" "To see agent, model and tokens, add to ~/.bashrc: eval \"\$(wissetty bash theme)\""
elif [[ -z "$(value promptvars)" ]]; then
    print_result warn "The status is not shown, because promptvars is off" "Remove 'shopt -u promptvars' from ~/.bashrc"
else
    print_result pass "Wissetty theme loaded"
fi

print_section "Dependencies"
print_result pass "Interactive picker: built-in (nucleo-picker)"

# Usage: check_tool <minimum version> <purpose> <url> <name>...
# Wissetty works without these tools, so an old version is only a warning.
check_tool() {
    local minimum="$1" purpose="$2" url="$3" name version
    shift 3
    for name in "$@"; do
        if type -P "$name" >/dev/null; then
            version="$("$name" --version 2>/dev/null | awk 'NR == 1 { print $2 }')"
            if [[ -z "$version" ]]; then
                print_result pass "$name: installed"
            elif version_gte "$version" "$minimum"; then
                print_result pass "$name: $version"
            else
                print_result warn "$name: $version" "Version $minimum or higher recommended. Update: $url"
            fi
            return
        fi
    done
    print_result warn "$1 not found" "$purpose. See installation: $url"
}
check_tool 10.0.0 "Enhanced file discovery" "https://github.com/sharkdp/fd#installation" fd fdfind
check_tool 0.20.0 "Enhanced preview" "https://github.com/sharkdp/bat#installation" bat batcat

print_section "System"
wissetty_editor="$(value wissetty_editor)"
editor="$(value editor)"
if [[ -n "$wissetty_editor" ]]; then
    print_result pass "WISSETTY_EDITOR: $wissetty_editor"
    if [[ -n "$editor" ]]; then
        print_result info "EDITOR also set: $editor (ignored)"
    fi
elif [[ -n "$editor" ]]; then
    print_result pass "EDITOR: $editor"
    print_result info "TIP: Set WISSETTY_EDITOR for wissetty-specific editor"
else
    print_result warn "No editor configured" "export EDITOR=vim or export WISSETTY_EDITOR=vim"
fi

# Variables that still have their name from before the rename
while IFS= read -r name; do
    if [[ -n "$name" ]]; then
        print_result warn "FORGE_$name is the old name" "Rename it to WISSETTY_$name"
    fi
done <<<"$(sed -n 's/^legacy_\(.*\)=1$/\1/p' "$report_dir/interactive")"

path="$(value path)"
if [[ "${path:-$PATH}" == *"/usr/local/bin"* || "${path:-$PATH}" == *"/usr/bin"* ]]; then
    print_result pass "PATH: configured"
else
    print_result warn "PATH may need common directories" "Ensure /usr/local/bin or /usr/bin is in PATH"
fi

print_section "Keyboard Configuration"
# Usage: check_setting <name> <1 if configured> <where to change it>
check_setting() {
    if [[ "$2" == 1 ]]; then
        print_result pass "$1: the Alt/Option key works as Meta"
    else
        print_result warn "$1: the Alt/Option key may not work as Meta" "Word navigation with Alt+F and Alt+B needs: $3"
    fi
}
# Prints 1 if a file contains the pattern.
# Usage: contains <file> <pattern>
contains() {
    if grep -q "$2" "$1" 2>/dev/null; then echo 1; fi
}
true_value='[[:space:]]*:[[:space:]]*true'
case "$(uname):${TERM_PROGRAM:-${TERM-}}" in
    Darwin:vscode)
        check_setting "VS Code" \
            "$(contains "$HOME/Library/Application Support/Code/User/settings.json" "\"terminal.integrated.macOptionIsMeta\"$true_value")" \
            '"terminal.integrated.macOptionIsMeta": true in settings.json'
        ;;
    Darwin:iTerm.app)
        setting="$(defaults read com.googlecode.iterm2 2>/dev/null | grep -E '"(Left |Right )?Option Key Sends"' | grep -o '[0-9]' | head -n 1)"
        check_setting "iTerm2" "$([[ "$setting" == 2 ]] && echo 1)" "Preferences → Profiles → Keys → Left/Right Option Key → Esc+"
        ;;
    Darwin:Apple_Terminal)
        setting="$(defaults read com.apple.Terminal 2>/dev/null | grep 'useOptionAsMetaKey' | grep -o '[0-9]' | head -n 1)"
        check_setting "Terminal.app" "$setting" "Preferences → Profiles → Keyboard → Use Option as Meta key"
        ;;
    Linux:vscode)
        check_setting "VS Code" \
            "$(contains "$HOME/.config/Code/User/settings.json" "\"terminal.integrated.\(sendAltAsMetaKey\|macOptionIsMeta\)\"$true_value")" \
            '"terminal.integrated.sendAltAsMetaKey": true in settings.json'
        ;;
    *)
        print_result info "Word navigation needs a terminal that sends Alt/Option as Meta, which most do by default"
        ;;
esac
print_result info "Run 'wissetty bash keyboard' for detailed keyboard shortcuts"

print_section "Nerd Font"
nerd_font="$(value nerd_font)"
nerd_font="${nerd_font:-$(value use_nerd_font)}"
case "$nerd_font" in
    "" | 1 | true)
        print_result pass "Nerd Font: enabled"
        printf '\n%s\n' "${YELLOW}Visual Check [Manual Verification Required]$RESET"
        printf '   %s\n\n' "${BOLD}󱙺 WISSETTY 33.0k$RESET $CYAN tonic-1.0$RESET"
        printf '   %s\n' "Wissetty uses Nerd Fonts to enrich cli experience, can you see all the icons clearly without any overlap?"
        printf '   %s\n' "If you see boxes (□) or question marks (?), install a Nerd Font from:"
        printf '   %s\n' "${DIM}https://www.nerdfonts.com/$RESET"
        ;;
    *) print_result warn "Nerd Font: disabled ($nerd_font)" "Enable it with: export NERD_FONT=1" ;;
esac

# Last, because `wissetty bash setup` ends with this report
print_section "Login Shell"
if [[ -n "$(value plugin login)" ]]; then
    print_result pass "Wissetty plugin loaded in login shells"
elif [[ -n "$(value plugin)" ]]; then
    # Bash reads only the first of these files
    login_file=".bash_profile"
    for name in .bash_profile .bash_login .profile; do
        if [[ -r "$HOME/$name" ]]; then
            login_file="$name"
            break
        fi
    done
    print_result warn "Wissetty plugin not loaded in login shells" "Terminals on macOS and SSH sessions start login shells, which do not read ~/.bashrc"
    print_result info "Add to ~/$login_file: [ -n \"\$BASH_VERSION\" ] && [ -r ~/.bashrc ] && . ~/.bashrc"
else
    print_result info "Not checked, because the plugin is not loaded"
fi

printf '\n'
if ((failed > 0)); then
    printf '%s\n' "${RED}[ERROR]$RESET $BOLD$failed failed$RESET $DIM($warnings warnings, $passed passed)$RESET"
    exit 1
elif ((warnings > 0)); then
    printf '%s\n' "${YELLOW}[WARN]$RESET $BOLD$warnings warnings$RESET $DIM($passed passed)$RESET"
else
    printf '%s\n' "${GREEN}[OK]$RESET ${BOLD}All checks passed$RESET $DIM($passed)$RESET"
fi
