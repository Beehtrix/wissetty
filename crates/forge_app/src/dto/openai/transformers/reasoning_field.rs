use forge_domain::Transformer;

use crate::dto::openai::Request;

/// Moves the flat text of earlier reasoning from `reasoning_content` to
/// `reasoning`, the field that Cerebras and Ollama read.
///
/// This transformer must run after `ReasoningContent`, which creates the flat
/// text.
pub struct ReasoningField;

impl Transformer for ReasoningField {
    type Value = Request;

    fn transform(&mut self, mut request: Self::Value) -> Self::Value {
        for message in request.messages.iter_mut().flatten() {
            message.reasoning = message.reasoning_content.take();
        }
        request
    }
}
