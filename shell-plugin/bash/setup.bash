# !! Contents within this block are managed by 'wissetty bash setup' !!
# !! Do not edit manually - changes will be overwritten !!

if [[ $- == *i* ]]; then
    # Load wissetty shell plugin (commands, completions, keybindings), or put its
    # prompt hooks back when this file is read again
    if [[ -z "${_WISSETTY_PLUGIN_LOADED-}" ]]; then
        eval "$(wissetty bash plugin)"
    else
        _wissetty_install_hooks
    fi

    # Load wissetty shell theme (prompt with AI context) if not already loaded
    if [[ -z "${_WISSETTY_THEME_LOADED-}" ]]; then
        eval "$(wissetty bash theme)"
    fi
fi
