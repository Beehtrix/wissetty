use derive_setters::Setters;
use merge::Merge;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tracing::debug;

use crate::{Context, Role};

/// Configuration for automatic context compaction
#[derive(Debug, Clone, Serialize, Deserialize, Merge, Setters, JsonSchema, PartialEq)]
#[setters(strip_option, into)]
pub struct Compact {
    /// Number of most recent messages to preserve during compaction.
    /// These messages are never summarized, even if the context stays above
    /// the token threshold. Unset means that the configured value applies, then
    /// [`Compact::DEFAULT_RETENTION_WINDOW`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(strategy = crate::merge::option)]
    pub retention_window: Option<usize>,

    /// Usual share of the context that an automatic compaction summarizes,
    /// measured in tokens from the first assistant message on. It summarizes
    /// more only if the context would stay above the token threshold. Valid
    /// values are between 0.0 and 1.0, where 0.0 means no automatic compaction
    /// and 1.0 allows summarizing all messages. The messages of
    /// retention_window are never summarized. Unset means that the configured
    /// value applies, then [`Compact::DEFAULT_EVICTION_WINDOW`].
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_percentage"
    )]
    #[merge(strategy = crate::merge::option)]
    pub eviction_window: Option<f64>,

    /// Maximum number of tokens before triggering compaction. This acts as an
    /// absolute cap and is combined with
    /// `token_threshold_percentage` by taking the lower value.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[merge(strategy = crate::merge::option)]
    pub token_threshold: Option<usize>,

    /// Maximum percentage of the model context window used to derive the token
    /// threshold before triggering compaction. This is combined with
    /// `token_threshold` by taking the lower value.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_percentage"
    )]
    #[merge(strategy = crate::merge::option)]
    pub token_threshold_percentage: Option<f64>,

    /// Maximum number of conversation turns before triggering compaction
    #[serde(skip_serializing_if = "Option::is_none")]
    #[merge(strategy = crate::merge::option)]
    pub turn_threshold: Option<usize>,

    /// Maximum number of messages before triggering compaction
    #[serde(skip_serializing_if = "Option::is_none")]
    #[merge(strategy = crate::merge::option)]
    pub message_threshold: Option<usize>,

    /// Whether to trigger compaction when the last message is from a user
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(strategy = crate::merge::option)]
    pub on_turn_end: Option<bool>,
}

fn deserialize_optional_percentage<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;

    let value = Option::<f64>::deserialize(deserializer)?;
    if let Some(value) = value
        && !(0.0..=1.0).contains(&value)
    {
        return Err(Error::custom(format!(
            "percentage must be between 0.0 and 1.0, got {value}"
        )));
    }
    Ok(value)
}

impl Default for Compact {
    fn default() -> Self {
        Self::new()
    }
}

impl Compact {
    /// Messages to preserve when neither the agent nor the configuration sets
    /// `retention_window`
    pub const DEFAULT_RETENTION_WINDOW: usize = 0;

    /// Share of the context to summarize when neither the agent nor the
    /// configuration sets `eviction_window`
    pub const DEFAULT_EVICTION_WINDOW: f64 = 0.5;

    /// Limit of a summary in tokens when no `token_threshold` is set
    const DEFAULT_SUMMARY_LIMIT: usize = 25_000;

    /// Creates a new compaction configuration with all fields unset
    pub fn new() -> Self {
        Self {
            token_threshold: None,
            token_threshold_percentage: None,
            turn_threshold: None,
            message_threshold: None,
            eviction_window: None,
            retention_window: None,
            on_turn_end: None,
        }
    }

    /// Returns the largest size of a summary in tokens: a quarter of
    /// `token_threshold`
    pub fn summary_limit(&self) -> usize {
        self.token_threshold
            .map_or(Self::DEFAULT_SUMMARY_LIMIT, |threshold| threshold / 4)
    }

    /// Determines if compaction should be triggered based on the current
    /// context
    pub fn should_compact(&self, context: &Context, token_count: usize) -> bool {
        self.should_compact_due_to_tokens(token_count)
            || self.should_compact_due_to_turns(context)
            || self.should_compact_due_to_messages(context)
            || self.should_compact_on_turn_end(context)
    }

    /// Determines if the result of a compaction is clearly smaller than the
    /// original context. Otherwise the limit that triggered the compaction
    /// would soon be reached again, possibly after every response.
    ///
    /// For at least one limit that was reached, the tokens, messages or user
    /// turns must decrease by a tenth of that limit. A compaction at the end of
    /// a turn has no limit to stay below, so any change is enough.
    ///
    /// # Arguments
    ///
    /// * `before` - The context that triggered the compaction
    /// * `token_count` - The token count that triggered the compaction
    /// * `after` - The compacted context
    pub fn is_effective(&self, before: &Context, token_count: usize, after: &Context) -> bool {
        let reduced = |limit: Option<usize>, count: fn(&Context) -> usize| {
            let reduction = count(before).saturating_sub(count(after));
            limit.is_some_and(|limit| reduction >= limit.div_ceil(10).max(1))
        };

        (self.should_compact_due_to_tokens(token_count)
            && reduced(self.token_threshold, Context::token_count_approx))
            || (self.should_compact_due_to_messages(before)
                && reduced(self.message_threshold, |context| context.messages.len()))
            || (self.should_compact_due_to_turns(before)
                && reduced(self.turn_threshold, count_turns))
            || (self.should_compact_on_turn_end(before) && before != after)
    }

    /// Determines if an automatic compaction can stop: it is effective and the
    /// context is expected to be below the token threshold. Always true if this
    /// threshold was not reached before.
    ///
    /// The size after the compaction is only an estimate, which can be far
    /// below the count of the provider. It is therefore scaled by the ratio of
    /// both numbers before the compaction.
    ///
    /// # Arguments
    ///
    /// * `before` - The context that triggered the compaction
    /// * `token_count` - The token count that triggered the compaction
    /// * `after` - The compacted context
    pub fn is_sufficient(&self, before: &Context, token_count: usize, after: &Context) -> bool {
        if !self.should_compact_due_to_tokens(token_count) {
            return true;
        }

        let ratio = token_count as f64 / before.token_count_approx().max(1) as f64;
        let expected = (after.token_count_approx() as f64 * ratio) as usize;
        !self.should_compact_due_to_tokens(expected)
            && self.is_effective(before, token_count, after)
    }

    /// Checks if compaction should be triggered due to token count exceeding
    /// threshold
    fn should_compact_due_to_tokens(&self, token_count: usize) -> bool {
        if let Some(token_threshold) = self.token_threshold {
            debug!(tokens = ?token_count, "Token count");
            // use provided prompt_tokens if available, otherwise estimate token
            // count
            token_count >= token_threshold
        } else {
            false
        }
    }

    /// Checks if compaction should be triggered due to turn count exceeding
    /// threshold
    fn should_compact_due_to_turns(&self, context: &Context) -> bool {
        if let Some(turn_threshold) = self.turn_threshold {
            count_turns(context) >= turn_threshold
        } else {
            false
        }
    }

    /// Checks if compaction should be triggered due to message count exceeding
    /// threshold
    fn should_compact_due_to_messages(&self, context: &Context) -> bool {
        if let Some(message_threshold) = self.message_threshold {
            // Count messages directly from context
            let msg_count = context.messages.len();
            msg_count >= message_threshold
        } else {
            false
        }
    }

    /// Checks if compaction should be triggered when the last message is from a
    /// user
    fn should_compact_on_turn_end(&self, context: &Context) -> bool {
        if let Some(true) = self.on_turn_end {
            context
                .messages
                .last()
                .map(|message| message.has_role(Role::User))
                .unwrap_or(false)
        } else {
            false
        }
    }
}

/// Counts the user messages of a context, including summaries
fn count_turns(context: &Context) -> usize {
    context
        .messages
        .iter()
        .filter(|message| message.has_role(Role::User))
        .count()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::MessagePattern;

    /// Creates a Context from a condensed string pattern where:
    /// - 'u' = User message
    /// - 'a' = Assistant message
    /// - 's' = System message Example: ctx("uau") creates User -> Assistant ->
    ///   User messages
    fn ctx(pattern: &str) -> Context {
        MessagePattern::new(pattern).build()
    }

    #[test]
    fn test_should_compact_due_to_tokens_exceeds_threshold() {
        let fixture = Compact::new().token_threshold(100_usize);
        let actual = fixture.should_compact_due_to_tokens(150);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_tokens_under_threshold() {
        let fixture = Compact::new().token_threshold(100_usize);
        let actual = fixture.should_compact_due_to_tokens(50);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_tokens_equals_threshold() {
        let fixture = Compact::new().token_threshold(100_usize);
        let actual = fixture.should_compact_due_to_tokens(100);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_tokens_no_threshold() {
        let fixture = Compact::new();
        let actual = fixture.should_compact_due_to_tokens(1000);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_turns_exceeds_threshold() {
        let fixture = Compact::new().turn_threshold(2_usize);
        let context = ctx("uauau");

        let actual = fixture.should_compact_due_to_turns(&context);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_turns_under_threshold() {
        let fixture = Compact::new().turn_threshold(3_usize);
        let context = ctx("ua");
        let actual = fixture.should_compact_due_to_turns(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_turns_equals_threshold() {
        let fixture = Compact::new().turn_threshold(2_usize);
        let context = ctx("uau");
        let actual = fixture.should_compact_due_to_turns(&context);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_turns_no_threshold() {
        let fixture = Compact::new();
        let context = ctx("uuu");
        let actual = fixture.should_compact_due_to_turns(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_turns_ignores_non_user_messages() {
        let fixture = Compact::new().turn_threshold(2_usize);
        let context = ctx("uasa");
        let actual = fixture.should_compact_due_to_turns(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_messages_exceeds_threshold() {
        let fixture = Compact::new().message_threshold(3_usize);
        let context = ctx("uaua");
        let actual = fixture.should_compact_due_to_messages(&context);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_messages_under_threshold() {
        let fixture = Compact::new().message_threshold(5_usize);
        let context = ctx("ua");
        let actual = fixture.should_compact_due_to_messages(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_messages_equals_threshold() {
        let fixture = Compact::new().message_threshold(3_usize);
        let context = ctx("uau");
        let actual = fixture.should_compact_due_to_messages(&context);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_messages_no_threshold() {
        let fixture = Compact::new();
        let context = ctx("uauau");
        let actual = fixture.should_compact_due_to_messages(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_no_thresholds_set() {
        let fixture = Compact::new();
        let context = ctx("ua");
        let actual = fixture.should_compact(&context, 1000);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_token_threshold_triggers() {
        let fixture = Compact::new().token_threshold(100_usize);
        let context = ctx("u");
        let actual = fixture.should_compact(&context, 150);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_turn_threshold_triggers() {
        let fixture = Compact::new().turn_threshold(1_usize);
        let context = ctx("uau");
        let actual = fixture.should_compact(&context, 50);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_message_threshold_triggers() {
        let fixture = Compact::new().message_threshold(2_usize);
        let context = ctx("uau");
        let actual = fixture.should_compact(&context, 50);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_multiple_thresholds_any_triggers() {
        let fixture = Compact::new()
            .token_threshold(200_usize)
            .turn_threshold(5_usize)
            .message_threshold(10_usize);
        let context = ctx("ua");
        let actual = fixture.should_compact(&context, 250); // Only token threshold exceeded
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_multiple_thresholds_none_trigger() {
        let fixture = Compact::new()
            .token_threshold(200_usize)
            .turn_threshold(5_usize)
            .message_threshold(10_usize);
        let context = ctx("ua");
        let actual = fixture.should_compact(&context, 100); // All thresholds under limit
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_empty_context() {
        let fixture = Compact::new().message_threshold(1_usize);
        let context = ctx("");
        let actual = fixture.should_compact(&context, 0);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_last_user_message_enabled_user_last() {
        let fixture = Compact::new().on_turn_end(true);
        let context = ctx("au");
        let actual = fixture.should_compact_on_turn_end(&context);
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_last_user_message_enabled_assistant_last() {
        let fixture = Compact::new().on_turn_end(true);
        let context = ctx("ua");
        let actual = fixture.should_compact_on_turn_end(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_last_user_message_enabled_system_last() {
        let fixture = Compact::new().on_turn_end(true);
        let context = ctx("us");
        let actual = fixture.should_compact_on_turn_end(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_last_user_message_disabled() {
        let fixture = Compact::new().on_turn_end(false);
        let context = ctx("au");
        let actual = fixture.should_compact_on_turn_end(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_last_user_message_not_configured() {
        let fixture = Compact::new(); // No configuration set
        let context = ctx("au");
        let actual = fixture.should_compact_on_turn_end(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_due_to_last_user_message_empty_context() {
        let fixture = Compact::new().on_turn_end(true);
        let context = ctx("");
        let actual = fixture.should_compact_on_turn_end(&context);
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_last_user_message_integration() {
        let fixture = Compact::new().on_turn_end(true);
        let context = ctx("au");
        let actual = fixture.should_compact(&context, 10); // Low token count, no other thresholds
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_last_user_message_integration_disabled() {
        let fixture = Compact::new().on_turn_end(false);
        let context = ctx("au");
        let actual = fixture.should_compact(&context, 10); // Low token count, no other thresholds
        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_should_compact_multiple_conditions_with_last_user_message() {
        let fixture = Compact::new().token_threshold(200_usize).on_turn_end(true);
        let context = ctx("au");
        let actual = fixture.should_compact(&context, 50); // Token threshold not met, but last message is user
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_windows_distinguish_unset_from_zero() {
        let actual = [
            "{}",
            r#"{"retention_window": 0, "eviction_window": 0.0}"#,
            r#"{"retention_window": 4}"#,
        ]
        .map(|json| serde_json::from_str::<Compact>(json).unwrap());

        let expected = [
            Compact::new(),
            Compact::new()
                .retention_window(0_usize)
                .eviction_window(0.0),
            Compact::new().retention_window(4_usize),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_eviction_window_rejects_out_of_range() {
        let actual = serde_json::from_str::<Compact>(r#"{"eviction_window": 1.5}"#);
        assert!(actual.is_err());
    }

    #[test]
    fn test_is_effective_needs_a_tenth_of_the_message_limit() {
        let fixture = Compact::new().message_threshold(20_usize);
        let before = ctx(&"a".repeat(20));

        let actual =
            [20, 19, 18].map(|len| fixture.is_effective(&before, 0, &ctx(&"a".repeat(len))));

        let expected = [false, false, true];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_effective_needs_a_tenth_of_the_token_limit() {
        // Each message has 3 tokens
        let fixture = Compact::new().token_threshold(60_usize);
        let before = ctx(&"a".repeat(20));

        let actual =
            [20, 19, 18].map(|len| fixture.is_effective(&before, 60, &ctx(&"a".repeat(len))));

        let expected = [false, false, true];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_sufficient_scales_the_estimate_to_the_reported_tokens() {
        // Each message has 3 tokens, so 20 messages are estimated as 60
        let fixture = Compact::new().token_threshold(100_usize);
        let before = ctx(&"a".repeat(20));

        // 120 reported tokens are twice the estimate
        let actual =
            [20, 17, 16].map(|len| fixture.is_sufficient(&before, 120, &ctx(&"a".repeat(len))));

        let expected = [false, false, true];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_sufficient_ignores_a_token_limit_that_was_not_reached() {
        let fixture = Compact::new()
            .token_threshold(100_usize)
            .message_threshold(20_usize);
        let before = ctx(&"a".repeat(20));

        let actual = fixture.is_sufficient(&before, 99, &before);

        let expected = true;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_effective_needs_fewer_turns() {
        let fixture = Compact::new().turn_threshold(3_usize);
        let before = ctx("uauaua");

        let actual =
            ["uauu", "uuua", "uua"].map(|after| fixture.is_effective(&before, 0, &ctx(after)));

        let expected = [false, false, true];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_effective_ignores_limits_that_were_not_reached() {
        let fixture = Compact::new()
            .message_threshold(6_usize)
            .turn_threshold(100_usize);

        // Fewer turns, but as many messages as before
        let actual = fixture.is_effective(&ctx("uauaua"), 0, &ctx("uaaaaa"));

        let expected = false;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_effective_on_turn_end_accepts_any_change() {
        let fixture = Compact::new().on_turn_end(true);
        let before = ctx("uaau");

        let actual = ["uaau", "uau"].map(|after| fixture.is_effective(&before, 0, &ctx(after)));

        let expected = [false, true];
        assert_eq!(actual, expected);
    }
}
