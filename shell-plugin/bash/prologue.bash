# Start of the generated plugin. The end is in epilogue.bash.
#
# Aliases of the user must not change the functions, and they are expanded while
# a line is read, so they are switched off on a line of its own.
_WISSETTY_ALIASES=$(shopt -p expand_aliases); shopt -u expand_aliases
if [[ $- != *i* ]]; then
    :
elif ((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] < 404)); then
    printf '%s\n' "wissetty: the shell plugin needs Bash 4.4 or later, this is $BASH_VERSION" >&2
elif [[ -n "${_WISSETTY_PLUGIN_LOADED-}" ]]; then
    _wissetty_install_hooks
else
