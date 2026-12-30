use derive_setters::Setters;
use serde::{Deserialize, Serialize};

use crate::{ConversationId, Event, MessageQueue};

#[derive(Debug, Serialize, Deserialize, Clone, Setters)]
#[setters(into, strip_option)]
pub struct ChatRequest {
    pub event: Event,
    pub conversation_id: ConversationId,
    /// Messages that the user writes during the turn, if the UI takes them
    #[serde(skip)]
    pub messages: Option<MessageQueue>,
}

impl ChatRequest {
    pub fn new(content: Event, conversation_id: ConversationId) -> Self {
        Self { event: content, conversation_id, messages: None }
    }
}
