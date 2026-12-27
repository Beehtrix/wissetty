use forge_domain::Transformer;

use crate::dto::openai::Request;

/// Makes the request compatible with the Cerebras API.
///
/// Cerebras does not support parallel tool calls and expects earlier reasoning
/// in the `reasoning` field. This transformer must run after
/// `ReasoningContent`, which creates the flat text.
pub struct MakeCerebrasCompat;

impl Transformer for MakeCerebrasCompat {
    type Value = Request;

    fn transform(&mut self, mut request: Self::Value) -> Self::Value {
        // remove fields that are not supported by cerebras.
        request.parallel_tool_calls = None;
        for message in request.messages.iter_mut().flatten() {
            message.reasoning = message.reasoning_content.take();
        }
        request
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_parallel_tool_calls_dropped() {
        use crate::dto::openai::{FunctionDescription, FunctionType, Request, Tool};

        let fixture = Request::default()
            .tools(vec![Tool {
                r#type: FunctionType,
                function: FunctionDescription {
                    description: Some("test".to_string()),
                    name: "test".to_string(),
                    parameters: serde_json::json!({}),
                },
            }])
            .parallel_tool_calls(true);
        let mut transformer = MakeCerebrasCompat;
        let actual = transformer.transform(fixture);
        let expected = None;
        assert_eq!(actual.parallel_tool_calls, expected);
    }
}
