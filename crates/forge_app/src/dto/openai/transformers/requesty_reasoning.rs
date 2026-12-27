use forge_domain::Transformer;

use super::reasoning_content::ReasoningContent;
use crate::dto::openai::Request;

/// Transformer that converts structured reasoning details to the flat
/// `reasoning_content` and `reasoning_signature` fields of Requesty.
///
/// Requesty has one signature field per message, so only the first signature
/// is sent.
pub struct RequestyReasoning;

impl Transformer for RequestyReasoning {
    type Value = Request;

    fn transform(&mut self, mut request: Self::Value) -> Self::Value {
        for message in request.messages.iter_mut().flatten() {
            message.reasoning_signature = message
                .reasoning_details
                .iter()
                .flatten()
                .filter(|detail| detail.r#type == "reasoning.text")
                .find_map(|detail| detail.signature.clone());
        }
        ReasoningContent.transform(request)
    }
}

#[cfg(test)]
mod tests {
    use forge_domain::{ContextMessage, ReasoningFull};
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::dto::openai::Message;

    fn fixture(details: Option<Vec<ReasoningFull>>) -> Request {
        let message = ContextMessage::assistant("answer", None, details, None);
        Request::default().messages(vec![Message::from(message)])
    }

    #[test]
    fn test_signature_and_text_are_sent_flat() {
        let detail = ReasoningFull::default()
            .type_of("reasoning.text".to_string())
            .text("thinking".to_string())
            .signature("S1".to_string());
        let fixture = fixture(Some(vec![detail]));

        let actual = serde_json::to_value(RequestyReasoning.transform(fixture).messages).unwrap();

        let expected = serde_json::json!([{
            "role": "assistant",
            "content": "answer",
            "reasoning_content": "thinking",
            "reasoning_signature": "S1"
        }]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_message_without_reasoning_is_unchanged() {
        let fixture = fixture(None);

        let actual = serde_json::to_value(RequestyReasoning.transform(fixture).messages).unwrap();

        let expected = serde_json::json!([{ "role": "assistant", "content": "answer" }]);
        assert_eq!(actual, expected);
    }
}
