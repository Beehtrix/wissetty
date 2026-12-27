use forge_domain::{ContextSummary, Role, Transformer};

/// Removes repeated content from the messages of a specific role.
///
/// Consecutive messages of one role share a summary block. Within each block of
/// the specified role, content that is identical to the content directly before
/// it is removed. Distinct content is always kept in its original order,
/// because a later message can correct an earlier one. Blocks of other roles
/// are preserved as-is.
pub struct DedupeRole {
    role: Role,
}

impl DedupeRole {
    /// Creates a new DedupeRole transformer for the specified role.
    ///
    /// # Arguments
    ///
    /// * `role` - The role whose repeated content is removed
    pub fn new(role: Role) -> Self {
        Self { role }
    }
}

impl Transformer for DedupeRole {
    type Value = ContextSummary;

    fn transform(&mut self, mut summary: Self::Value) -> Self::Value {
        for message in summary.messages.iter_mut() {
            if message.role == self.role {
                message.contents.dedup();
            }
        }

        summary
    }
}

#[cfg(test)]
mod tests {
    use forge_domain::{SummaryBlock, SummaryMessage};
    use pretty_assertions::assert_eq;

    use super::*;

    fn block(role: Role, texts: &[&str]) -> SummaryBlock {
        SummaryBlock::new(
            role,
            texts
                .iter()
                .map(|text| SummaryMessage::content(*text))
                .collect(),
        )
    }

    #[test]
    fn test_keeps_distinct_messages_in_order() {
        let fixture = ContextSummary::new(vec![block(
            Role::User,
            &["Change file X", "Do not change file X after all"],
        )]);

        let actual = DedupeRole::new(Role::User).transform(fixture);

        let expected = ContextSummary::new(vec![block(
            Role::User,
            &["Change file X", "Do not change file X after all"],
        )]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_keeps_identical_consecutive_messages_once() {
        let fixture = ContextSummary::new(vec![block(
            Role::User,
            &["Continue", "Continue", "Continue", "Stop"],
        )]);

        let actual = DedupeRole::new(Role::User).transform(fixture);

        let expected = ContextSummary::new(vec![block(Role::User, &["Continue", "Stop"])]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_keeps_message_repeated_after_a_different_one() {
        let fixture = ContextSummary::new(vec![block(Role::User, &["Use A", "Use B", "Use A"])]);

        let actual = DedupeRole::new(Role::User).transform(fixture);

        let expected = ContextSummary::new(vec![block(Role::User, &["Use A", "Use B", "Use A"])]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_keeps_identical_messages_in_separate_blocks() {
        let fixture = ContextSummary::new(vec![
            block(Role::User, &["Continue"]),
            block(Role::Assistant, &["Done"]),
            block(Role::User, &["Continue"]),
        ]);

        let actual = DedupeRole::new(Role::User).transform(fixture);

        let expected = ContextSummary::new(vec![
            block(Role::User, &["Continue"]),
            block(Role::Assistant, &["Done"]),
            block(Role::User, &["Continue"]),
        ]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_preserves_other_roles() {
        let fixture = ContextSummary::new(vec![block(Role::Assistant, &["Done", "Done"])]);

        let actual = DedupeRole::new(Role::User).transform(fixture);

        let expected = ContextSummary::new(vec![block(Role::Assistant, &["Done", "Done"])]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_handles_empty_summary() {
        let fixture = ContextSummary::new(vec![]);

        let actual = DedupeRole::new(Role::User).transform(fixture);

        let expected = ContextSummary::new(vec![]);
        assert_eq!(actual, expected);
    }
}
