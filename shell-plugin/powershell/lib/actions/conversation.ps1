# Conversations

# Makes a conversation the active one and remembers the previous one
function _wissetty_switch_conversation([string]$Id) {
    if ($ConversationId -and $ConversationId -cne $Id) { $script:PreviousConversationId = $ConversationId }
    $script:ConversationId = $Id
}

function _wissetty_clear_conversation {
    if ($ConversationId) { $script:PreviousConversationId = $ConversationId }
    $script:ConversationId = ''
}

# Switches to a conversation and shows its content and details
function _wissetty_open_conversation([string]$Id) {
    _wissetty_switch_conversation $Id
    Write-Host
    _wissetty_exec conversation, show, $Id
    _wissetty_exec conversation, info, $Id
    _wissetty_log success "Switched to conversation $Bold$Id$Reset"
}

function _wissetty_action_conversation([string]$Text) {
    $id = $Text
    # Like cd -
    if ($id -eq '-') { $id = $PreviousConversationId }
    if (-not $id) { $id = _wissetty_select conversation }
    if ($id) { _wissetty_open_conversation $id }
}

function _wissetty_action_conversation_tree {
    if (-not $ConversationId) {
        _wissetty_log error 'No active conversation. Start a conversation first or use :conversation to see existing ones'
        return
    }
    $id = _wissetty_select conversation, --parent, $ConversationId
    if ($id) { _wissetty_open_conversation $id }
}

function _wissetty_action_clone([string]$Text) {
    $id = $Text
    if (-not $id) { $id = _wissetty_select conversation }
    if (-not $id) { return }

    $original = $ConversationId
    _wissetty_log info "Cloning conversation $Bold$id$Reset"
    $output = _wissetty_start $Executable conversation, clone, $id -Capture
    if ($ExitCode -ne 0) {
        _wissetty_log error "Failed to clone conversation: $output"
        return
    }
    $new = [regex]::Matches($output, '[a-f0-9-]{36}') | Select-Object -Last 1
    if (-not $new) {
        _wissetty_log error 'Failed to extract new conversation ID from clone output'
        return
    }
    _wissetty_switch_conversation $new.Value
    _wissetty_log success "Switched to conversation $Bold$($new.Value)$Reset"
    if ($id -cne $original) {
        Write-Host
        _wissetty_exec conversation, show, $new.Value
        Write-Host
        _wissetty_exec conversation, info, $new.Value
    }
}

function _wissetty_action_copy {
    if (-not $ConversationId) {
        _wissetty_log error 'No active conversation. Start a conversation first or use :conversation to see existing ones'
        return
    }
    $content = _wissetty_query conversation, show, --md, $ConversationId
    if (-not $content) {
        _wissetty_log error 'No assistant message found in the current conversation'
        return
    }
    try {
        Set-Clipboard -Value $content -ErrorAction Stop
    } catch {
        _wissetty_log error "Failed to copy to the clipboard: $($_.Exception.Message)"
        return
    }
    $lines = ($content -split '\n').Count
    $bytes = [Text.Encoding]::UTF8.GetByteCount($content)
    _wissetty_log success "Copied to clipboard $Gray[$lines lines, $bytes bytes]"
}

# Renames the current, a given or a selected conversation
function _wissetty_action_conversation_rename([string]$Text) {
    $id = $ConversationId
    # Spaces around the text must not hide an ID or become part of the name
    $name = $Text.Trim()
    if (-not $name) {
        $id = _wissetty_select conversation
        if (-not $id) { return }
        # Put the command with the current name into the command line to edit it
        $lines = (_wissetty_query conversation, stats, $id, --porcelain) -split '\r?\n'
        $title = @(@($lines) -match '^conversation +title +')[0] -replace '^conversation +title +'
        $script:Prefill = ":conversation-rename $id $title"
        return
    } elseif ($name -match '(?s)^([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})(?:\s+(.*))?$') {
        # Only a first word in the form of an ID selects another conversation
        $id, $name = $Matches[1], $Matches[2]
        if (-not $name) {
            _wissetty_log error 'Usage: :conversation-rename [[<id>] <name>]'
            return
        }
    } elseif (-not $id) {
        _wissetty_log error 'No active conversation. Start a conversation first or use :conversation to select one'
        return
    }
    _wissetty_exec conversation, rename, $id, $name
}

function _wissetty_action_conversation_delete([string]$Text) {
    $id = $Text
    if (-not $id) { $id = _wissetty_select conversation }
    if (-not $id) { return }

    if ((Read-Host "Delete conversation $id permanently? [y/N]") -notin 'y', 'yes') {
        _wissetty_log info 'Conversation kept'
        return
    }
    _wissetty_exec conversation, delete, $id
    # Keep the active conversation if it was not deleted
    if ($ExitCode -ne 0) { return }

    # Forget the ID, so that no prompt or `:c -` uses it again. An ID may be
    # typed in upper case, which -eq ignores.
    if ($ConversationId -eq $id) { $script:ConversationId = '' }
    if ($PreviousConversationId -eq $id) { $script:PreviousConversationId = '' }
}
