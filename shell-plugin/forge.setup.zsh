# !! Contents within this block are managed by 'wissetty zsh setup' !!
# !! Do not edit manually - changes will be overwritten !!

# Add required zsh plugins if not already present
if [[ ! " ${plugins[@]} " =~ " zsh-autosuggestions " ]]; then
    plugins+=(zsh-autosuggestions)
fi
if [[ ! " ${plugins[@]} " =~ " zsh-syntax-highlighting " ]]; then
    plugins+=(zsh-syntax-highlighting)
fi

# Load wissetty shell plugin (commands, completions, keybindings) if not already loaded
if [[ -z "$_WISSETTY_PLUGIN_LOADED" ]]; then
    eval "$(wissetty zsh plugin)"
fi

# Load wissetty shell theme (prompt with AI context) if not already loaded
if [[ -z "$_WISSETTY_THEME_LOADED" ]]; then
    eval "$(wissetty zsh theme)"
fi
