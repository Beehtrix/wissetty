# Basic session commands

function _wissetty_action_new([string]$Text) {
    _wissetty_clear_conversation
    $script:ActiveAgent = 'wissetty'
    if ($Text) {
        _wissetty_switch_conversation (_wissetty_query conversation, new)
        _wissetty_exec '-p', $Text, '--cid', $ConversationId
    } else {
        _wissetty_exec banner
    }
}

function _wissetty_action_info {
    if ($ConversationId) {
        _wissetty_exec info, --cid, $ConversationId
    } else {
        _wissetty_exec info
    }
}

function _wissetty_action_dump([string]$Text) {
    if ($Text -cmatch '^\s*(--)?html\s*$') {
        _wissetty_conversation_command dump --html
    } else {
        _wissetty_conversation_command dump
    }
}

function _wissetty_action_compact { _wissetty_conversation_command compact }

function _wissetty_action_retry { _wissetty_conversation_command retry }

function _wissetty_action_help { _wissetty_start $Executable list, command }

# Runs a subcommand of `conversation` for the active conversation
function _wissetty_conversation_command([string]$Subcommand, [string]$Option) {
    if (-not $ConversationId) {
        _wissetty_log error 'No active conversation. Start a conversation first or use :conversation to see existing ones'
        return
    }
    $arguments = 'conversation', $Subcommand, $ConversationId
    if ($Option) { $arguments += $Option }
    _wissetty_exec $arguments
}
