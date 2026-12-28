use forge_domain::{Effort, Transformer};

use crate::dto::openai::{Request, ThinkingConfig, ThinkingType};

/// Transformer that converts standard ReasoningConfig to z.ai's thinking format
///
/// Z.ai providers require reasoning to be set as `"thinking": {"type":
/// "enabled"}` while the codebase uses OpenAI's `reasoning` field with
/// ReasoningConfig structure. This transformer maps the standard reasoning
/// configuration to z.ai's format.
///
/// # Transformation Rules
///
/// - If `reasoning.enabled == Some(true)` → `thinking = {"type": "enabled"}`
/// - If `reasoning.enabled == Some(false)` → `thinking = {"type": "disabled"}`
/// - If `reasoning.effort == Some(Effort::None)` → `thinking = {"type":
///   "disabled"}`, also when `enabled` is set, because the effort `none` always
///   turns reasoning off
/// - If `reasoning` is None or `enabled` is None → no `thinking` field added
/// - GLM-4-32B cannot think and never gets the `thinking` field
/// - GLM-5.3 and GLM-5.4 always think and never get `disabled`, because z.ai
///   answers it with an error (<https://docs.z.ai/guides/capabilities/thinking>)
/// - Original `reasoning` field is removed after transformation
///
/// # Note
///
/// Z.ai only supports enabled/disabled state. Other ReasoningConfig fields
/// (`max_tokens`, other values of `effort`, `exclude`) are ignored as they are
/// not supported by z.ai's API.
pub struct SetZaiThinking;

impl Transformer for SetZaiThinking {
    type Value = Request;

    fn transform(&mut self, mut request: Self::Value) -> Self::Value {
        let is_model = |names: &[&str]| {
            request
                .model
                .as_ref()
                .is_some_and(|model| names.iter().any(|name| model.as_str().starts_with(name)))
        };
        let cannot_think = is_model(&["glm-4-32b"]);
        let always_thinks = is_model(&["glm-5.3", "glm-5.4"]);

        if let Some(reasoning) = request.reasoning.take()
            && let Some(enabled) = match reasoning.effort {
                Some(Effort::None) => Some(false),
                _ => reasoning.enabled,
            }
            && !cannot_think
            && (enabled || !always_thinks)
        {
            request.thinking = Some(ThinkingConfig {
                r#type: if enabled {
                    ThinkingType::Enabled
                } else {
                    ThinkingType::Disabled
                },
            });
        }

        request
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_effort_none_converts_to_thinking_disabled() {
        let fixture = [None, Some(true), Some(false)].map(|enabled| {
            Request::default().reasoning(forge_domain::ReasoningConfig {
                enabled,
                effort: Some(forge_domain::Effort::None),
                max_tokens: None,
                exclude: None,
            })
        });

        let actual = fixture.map(|request| SetZaiThinking.transform(request).thinking);

        let expected = [
            Some(ThinkingConfig { r#type: ThinkingType::Disabled }),
            Some(ThinkingConfig { r#type: ThinkingType::Disabled }),
            Some(ThinkingConfig { r#type: ThinkingType::Disabled }),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_other_effort_doesnt_add_thinking() {
        let fixture = Request::default()
            .reasoning(forge_domain::ReasoningConfig::default().effort(forge_domain::Effort::High));

        let actual = SetZaiThinking.transform(fixture).thinking;

        let expected = None;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_model_without_thinking_gets_no_thinking() {
        let fixture = [true, false].map(|enabled| {
            Request::default()
                .model(forge_domain::ModelId::new("glm-4-32b-0414-128k"))
                .reasoning(forge_domain::ReasoningConfig::default().enabled(enabled))
        });

        let actual = fixture.map(|request| {
            let request = SetZaiThinking.transform(request);
            (request.thinking, request.reasoning)
        });

        let expected = [(None, None), (None, None)];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_models_that_always_think_are_not_told_to_stop() {
        let fixture = ["glm-5.4", "glm-5.3", "glm-5.3-flash", "glm-5.2"].map(|model| {
            Request::default()
                .model(forge_domain::ModelId::new(model))
                .reasoning(forge_domain::ReasoningConfig::default().effort(Effort::None))
        });

        let actual = fixture.map(|request| SetZaiThinking.transform(request).thinking);

        let expected = [
            None,
            None,
            None,
            Some(ThinkingConfig { r#type: ThinkingType::Disabled }),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_reasoning_enabled_true_converts_to_thinking_enabled() {
        let fixture = Request::default().reasoning(forge_domain::ReasoningConfig {
            enabled: Some(true),
            effort: None,
            max_tokens: None,
            exclude: None,
        });

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        let expected_thinking = Some(ThinkingConfig { r#type: ThinkingType::Enabled });
        assert_eq!(actual.thinking, expected_thinking);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_reasoning_enabled_false_converts_to_thinking_disabled() {
        let fixture = Request::default().reasoning(forge_domain::ReasoningConfig {
            enabled: Some(false),
            effort: None,
            max_tokens: None,
            exclude: None,
        });

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        let expected_thinking = Some(ThinkingConfig { r#type: ThinkingType::Disabled });
        assert_eq!(actual.thinking, expected_thinking);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_reasoning_none_doesnt_add_thinking() {
        let fixture = Request::default();

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        assert_eq!(actual.thinking, None);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_reasoning_enabled_none_doesnt_add_thinking() {
        let fixture = Request::default().reasoning(forge_domain::ReasoningConfig {
            enabled: None,
            effort: None,
            max_tokens: None,
            exclude: None,
        });

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        assert_eq!(actual.thinking, None);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_reasoning_with_max_tokens_ignores_max_tokens() {
        let fixture = Request::default().reasoning(forge_domain::ReasoningConfig {
            enabled: Some(true),
            effort: None,
            max_tokens: Some(2048),
            exclude: None,
        });

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        let expected_thinking = Some(ThinkingConfig { r#type: ThinkingType::Enabled });
        assert_eq!(actual.thinking, expected_thinking);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_reasoning_with_effort_ignores_effort() {
        let fixture = Request::default().reasoning(forge_domain::ReasoningConfig {
            enabled: Some(true),
            effort: Some(forge_domain::Effort::High),
            max_tokens: None,
            exclude: None,
        });

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        let expected_thinking = Some(ThinkingConfig { r#type: ThinkingType::Enabled });
        assert_eq!(actual.thinking, expected_thinking);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_reasoning_with_exclude_ignores_exclude() {
        let fixture = Request::default().reasoning(forge_domain::ReasoningConfig {
            enabled: Some(true),
            effort: None,
            max_tokens: None,
            exclude: Some(true),
        });

        let mut transformer = SetZaiThinking;
        let actual = transformer.transform(fixture);

        let expected_thinking = Some(ThinkingConfig { r#type: ThinkingType::Enabled });
        assert_eq!(actual.thinking, expected_thinking);
        assert_eq!(actual.reasoning, None);
    }

    #[test]
    fn test_thinking_config_serialization() {
        let thinking = ThinkingConfig { r#type: ThinkingType::Enabled };
        let actual = serde_json::to_string(&thinking).unwrap();
        let expected = r#"{"type":"enabled"}"#;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_thinking_config_deserialization() {
        let json = r#"{"type":"disabled"}"#;
        let actual: ThinkingConfig = serde_json::from_str(json).unwrap();
        let expected = ThinkingConfig { r#type: ThinkingType::Disabled };
        assert_eq!(actual, expected);
    }
}
