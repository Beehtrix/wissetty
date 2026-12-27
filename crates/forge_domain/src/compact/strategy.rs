use crate::{Context, Role};

/// Strategy for context compaction that unifies different compaction approaches
#[derive(Debug, Clone)]
pub enum CompactionStrategy {
    /// Evicts at most this share of the tokens, counted from the first
    /// assistant message
    Evict(f64),
    /// Keeps this number of most recent messages
    Retain(usize),

    /// Selects the strategy with minimum retention
    Min(Box<CompactionStrategy>, Box<CompactionStrategy>),

    /// Selects the strategy with maximum retention
    Max(Box<CompactionStrategy>, Box<CompactionStrategy>),
}

impl CompactionStrategy {
    /// Create a percentage-based compaction strategy
    pub fn evict(percentage: f64) -> Self {
        Self::Evict(percentage)
    }

    /// Create a preserve-last-N compaction strategy
    pub fn retain(preserve_last_n: usize) -> Self {
        Self::Retain(preserve_last_n)
    }

    pub fn min(self, other: CompactionStrategy) -> Self {
        CompactionStrategy::Min(Box::new(self), Box::new(other))
    }

    pub fn max(self, other: CompactionStrategy) -> Self {
        CompactionStrategy::Max(Box::new(self), Box::new(other))
    }

    /// Converts the strategy to the number of most recent messages to keep.
    ///
    /// The budget of a percentage is counted from the first assistant message,
    /// because the messages before it are kept or already summarized. Only
    /// messages that fit completely into the budget are evicted.
    fn to_fixed(&self, context: &Context) -> usize {
        match self {
            CompactionStrategy::Evict(percentage) => {
                let length = context.messages.len();
                let Some(start) = first_assistant(context) else {
                    return length;
                };

                let candidates = context.messages.iter().skip(start);
                let total_tokens: usize = candidates.clone().map(|m| m.token_count_approx()).sum();
                let budget = (percentage.clamp(0.0, 1.0) * total_tokens as f64) as usize;
                if budget == 0 {
                    return length;
                }

                let evicted = candidates
                    .scan(0_usize, |used, message| {
                        *used = used.saturating_add(message.token_count_approx());
                        Some(*used)
                    })
                    .take_while(|used| *used <= budget)
                    .count();

                length.saturating_sub(start).saturating_sub(evicted)
            }
            CompactionStrategy::Retain(fixed) => *fixed,
            CompactionStrategy::Min(a, b) => a.to_fixed(context).min(b.to_fixed(context)),
            CompactionStrategy::Max(a, b) => a.to_fixed(context).max(b.to_fixed(context)),
        }
    }

    /// Find the sequence to compact using the unified algorithm
    pub fn eviction_range(&self, context: &Context) -> Option<(usize, usize)> {
        let retention = self.to_fixed(context);
        find_sequence_preserving_last_n(context, retention)
    }
}

/// Returns the index of the first assistant message. The system prompt and the
/// first prompt before it are never summarized. A previous summary before it is
/// not part of the range, but the new summary takes over its contents.
fn first_assistant(context: &Context) -> Option<usize> {
    context
        .messages
        .iter()
        .position(|message| message.has_role(Role::Assistant))
}

/// Finds a sequence in the context for compaction, starting from the first
/// assistant message and including all messages up to the last possible message
/// (respecting preservation window)
fn find_sequence_preserving_last_n(
    context: &Context,
    max_retention: usize,
) -> Option<(usize, usize)> {
    let messages = &context.messages;
    let start = first_assistant(context)?;

    // Index of the first message to keep
    let mut keep_from = messages.len().saturating_sub(max_retention);

    // Don't break between a tool call and its results: move back until the
    // first kept message is no result and the last evicted one is no call
    while keep_from > start
        && (messages
            .get(keep_from)
            .is_some_and(|message| message.has_tool_result())
            || messages
                .get(keep_from.saturating_sub(1))
                .is_some_and(|message| message.has_tool_call()))
    {
        keep_from = keep_from.saturating_sub(1);
    }

    // Return the sequence only if it has at least one message
    (keep_from > start).then(|| (start, keep_from.saturating_sub(1)))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{ContextMessage, MessagePattern};

    fn context_from_pattern(pattern: impl ToString) -> Context {
        MessagePattern::new(pattern.to_string()).build()
    }

    fn seq(pattern: impl ToString, preserve_last_n: usize) -> String {
        let pattern = pattern.to_string();
        let context = context_from_pattern(&pattern);

        let sequence = find_sequence_preserving_last_n(&context, preserve_last_n);

        let mut result = pattern.clone();
        if let Some((start, end)) = sequence {
            result.insert(start, '[');
            result.insert(end + 2, ']');
        }

        result
    }

    #[test]
    fn test_sequence_finding() {
        // Basic compaction scenarios
        let actual = seq("suaaau", 0);
        let expected = "su[aaau]";
        assert_eq!(actual, expected);

        let actual = seq("sua", 0);
        let expected = "su[a]";
        assert_eq!(actual, expected);

        let actual = seq("suauaa", 0);
        let expected = "su[auaa]";
        assert_eq!(actual, expected);

        // Tool call scenarios
        let actual = seq("suttu", 0);
        let expected = "su[ttu]";
        assert_eq!(actual, expected);

        let actual = seq("sutraau", 0);
        let expected = "su[traau]";
        assert_eq!(actual, expected);

        let actual = seq("utrutru", 0);
        let expected = "u[trutru]";
        assert_eq!(actual, expected);

        let actual = seq("uttarru", 0);
        let expected = "u[ttarru]";
        assert_eq!(actual, expected);

        let actual = seq("urru", 0);
        let expected = "urru";
        assert_eq!(actual, expected);

        let actual = seq("uturu", 0);
        let expected = "u[turu]";
        assert_eq!(actual, expected);

        // Preservation window scenarios
        let actual = seq("suaaaauaa", 0);
        let expected = "su[aaaauaa]";
        assert_eq!(actual, expected);

        let actual = seq("suaaaauaa", 3);
        let expected = "su[aaaa]uaa";
        assert_eq!(actual, expected);

        let actual = seq("suaaaauaa", 5);
        let expected = "su[aa]aauaa";
        assert_eq!(actual, expected);

        let actual = seq("suaaaauaa", 8);
        let expected = "suaaaauaa";
        assert_eq!(actual, expected);

        let actual = seq("suauaaa", 0);
        let expected = "su[auaaa]";
        assert_eq!(actual, expected);

        let actual = seq("suauaaa", 2);
        let expected = "su[aua]aa";
        assert_eq!(actual, expected);

        let actual = seq("suauaaa", 1);
        let expected = "su[auaa]a";
        assert_eq!(actual, expected);

        // Tool call atomicity preservation
        let actual = seq("sutrtrtra", 0);
        let expected = "su[trtrtra]";
        assert_eq!(actual, expected);

        let actual = seq("sutrtrtra", 1);
        let expected = "su[trtrtr]a";
        assert_eq!(actual, expected);

        let actual = seq("sutrtrtra", 2);
        let expected = "su[trtr]tra";
        assert_eq!(actual, expected);

        // Parallel tool calls
        let actual = seq("sutrtrtrra", 2);
        let expected = "su[trtr]trra";
        assert_eq!(actual, expected);

        let actual = seq("sutrtrtrra", 3);
        let expected = "su[trtr]trra";
        assert_eq!(actual, expected);

        let actual = seq("sutrrtrrtrra", 5);
        let expected = "su[trr]trrtrra";
        assert_eq!(actual, expected);

        let actual = seq("sutrrrrrra", 2);
        let expected = "sutrrrrrra"; // No compaction due to tool preservation logic
        assert_eq!(actual, expected);

        // Conversation patterns
        let actual = seq("suauauaua", 0);
        let expected = "su[auauaua]";
        assert_eq!(actual, expected);

        let actual = seq("suauauaua", 2);
        let expected = "su[auaua]ua";
        assert_eq!(actual, expected);

        let actual = seq("suauauaua", 6);
        let expected = "su[a]uauaua";
        assert_eq!(actual, expected);

        let actual = seq("sutruaua", 0);
        let expected = "su[truaua]";
        assert_eq!(actual, expected);

        let actual = seq("sutruaua", 3);
        let expected = "su[tru]aua";
        assert_eq!(actual, expected);

        // Special cases
        let actual = seq("saua", 0);
        let expected = "s[aua]";
        assert_eq!(actual, expected);

        let actual = seq("suaut", 0);
        let expected = "su[au]t";
        assert_eq!(actual, expected);

        // Edge cases
        let actual = seq("", 0);
        let expected = "";
        assert_eq!(actual, expected);

        let actual = seq("s", 0);
        let expected = "s";
        assert_eq!(actual, expected);

        let actual = seq("sua", 3);
        let expected = "sua";
        assert_eq!(actual, expected);

        let actual = seq("ut", 0);
        let expected = "ut"; // No compaction due to tool preservation
        assert_eq!(actual, expected);

        let actual = seq("suuu", 0);
        let expected = "suuu"; // No assistant messages, so no compaction
        assert_eq!(actual, expected);

        let actual = seq("ut", 1);
        let expected = "ut";
        assert_eq!(actual, expected);

        let actual = seq("ua", 0);
        let expected = "u[a]";
        assert_eq!(actual, expected);
    }

    /// First and last index that a strategy with this share evicts
    fn evict(context: &Context, percentage: f64) -> Option<(usize, usize)> {
        CompactionStrategy::evict(percentage).eviction_range(context)
    }

    #[test]
    fn test_evict_summarizes_at_most_the_share() {
        // One system message, one prompt and 200 messages of equal size
        let fixture = context_from_pattern(format!("su{}", "a".repeat(200)));

        let actual = [0.0, 0.2, 0.5, 0.8, 1.0, 1.5].map(|share| evict(&fixture, share));

        let expected = [
            None,
            Some((2, 41)),
            Some((2, 101)),
            Some((2, 161)),
            Some((2, 201)),
            Some((2, 201)),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_evict_does_not_count_messages_before_the_first_assistant() {
        let fixture = Context::default()
            .add_message(ContextMessage::system("s".repeat(40_000)))
            .add_message(ContextMessage::user("first summary".repeat(1_000), None))
            .add_message(ContextMessage::user("second summary".repeat(1_000), None));
        let fixture = (0..10).fold(fixture, |context, _| {
            context.add_message(ContextMessage::assistant("same size", None, None, None))
        });

        let actual = evict(&fixture, 0.5);

        let expected = Some((3, 7));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_evict_keeps_a_message_that_does_not_fit() {
        let fixture = Context::default()
            .add_message(ContextMessage::assistant("a".repeat(400), None, None, None))
            .add_message(ContextMessage::assistant("a".repeat(400), None, None, None))
            .add_message(ContextMessage::assistant("a".repeat(400), None, None, None));

        let actual = [0.3, 0.5, 0.7].map(|share| evict(&fixture, share));

        let expected = [None, Some((0, 0)), Some((0, 1))];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_max_uses_the_limit_that_keeps_more() {
        let fixture = context_from_pattern(format!("u{}", "a".repeat(10)));

        let actual = [2, 5, 8].map(|retention| {
            CompactionStrategy::evict(0.5)
                .max(CompactionStrategy::retain(retention))
                .eviction_range(&fixture)
        });

        let expected = [Some((1, 5)), Some((1, 5)), Some((1, 2))];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_tool_calls_stay_with_their_results() {
        // For each number of messages to keep, from 0 to 9
        let actual = (0..10).map(|n| seq("trrtrratr", n)).collect::<Vec<_>>();

        let expected = vec![
            "[trrtrratr]",
            "[trrtrra]tr",
            "[trrtrra]tr",
            "[trrtrr]atr",
            "[trr]trratr",
            "[trr]trratr",
            "[trr]trratr",
            "trrtrratr",
            "trrtrratr",
            "trrtrratr",
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_compact_strategy_conversion_equivalence() {
        // Create context using DSL: user, assistant, user, assistant, user
        let fixture = context_from_pattern("uauau");

        let percentage_strategy = CompactionStrategy::evict(0.6);
        let actual_sequence = percentage_strategy.eviction_range(&fixture);

        // Convert percentage to preserve_last_n and test equivalence
        let preserve_last_n = percentage_strategy.to_fixed(&fixture);
        let preserve_strategy = CompactionStrategy::retain(preserve_last_n);
        let expected_sequence = preserve_strategy.eviction_range(&fixture);
        assert_eq!(actual_sequence, expected_sequence);
    }

    #[test]
    fn test_compact_strategy_api_usage_example() {
        // Create context using DSL: user, assistant, user, assistant
        let fixture = context_from_pattern("uaua");

        // Use percentage-based strategy
        let percentage_strategy = CompactionStrategy::evict(0.4);
        percentage_strategy.to_fixed(&fixture);

        // Use fixed window strategy - preserve last 1 message, starting from
        // first assistant
        let preserve_strategy = CompactionStrategy::retain(1);
        let actual_sequence = preserve_strategy.eviction_range(&fixture);
        let expected = Some((1, 2)); // Start from first assistant at index 1
        assert_eq!(actual_sequence, expected);
    }

    #[test]
    fn test_empty_context_no_overflow() {
        // Test that empty context doesn't cause overflow
        let empty_context = Context::default();

        let percentage_strategy = CompactionStrategy::evict(0.4);
        let actual = percentage_strategy.to_fixed(&empty_context);
        let expected = 0;
        assert_eq!(actual, expected);

        let actual_range = percentage_strategy.eviction_range(&empty_context);
        assert_eq!(actual_range, None); // Should return None for empty context
    }

    #[test]
    fn test_single_message_context_no_overflow() {
        // Test that single message context doesn't cause overflow
        let single_context = context_from_pattern("s");

        let percentage_strategy = CompactionStrategy::evict(0.4);
        let actual = percentage_strategy.to_fixed(&single_context);
        let expected = 1; // Nothing to evict, so the message is kept
        assert_eq!(actual, expected);

        let actual_range = percentage_strategy.eviction_range(&single_context);
        assert_eq!(actual_range, None); // Should return None for single system message
    }
}
