use async_trait::async_trait;
use forge_domain::{Agent, Conversation, Environment, EventData, EventHandle, ResponsePayload};
use tracing::{debug, info};

use crate::compact::Compactor;

/// Hook handler that performs context compaction when needed
///
/// This handler checks if the conversation context has grown too large
/// and compacts it according to the agent's compaction configuration.
/// The handler mutates the conversation's context in-place if compaction
/// is triggered.
#[derive(Clone)]
pub struct CompactionHandler {
    agent: Agent,
    environment: Environment,
}

impl CompactionHandler {
    /// Creates a new compaction handler
    ///
    /// # Arguments
    /// * `agent` - The agent configuration containing compaction settings
    /// * `environment` - The environment configuration
    pub fn new(agent: Agent, environment: Environment) -> Self {
        Self { agent, environment }
    }
}

#[async_trait]
impl EventHandle<EventData<ResponsePayload>> for CompactionHandler {
    async fn handle(
        &self,
        _event: &EventData<ResponsePayload>,
        conversation: &mut Conversation,
    ) -> anyhow::Result<()> {
        if let Some(context) = &conversation.context {
            let token_count = context.token_count();
            if self.agent.compact.should_compact(context, *token_count) {
                info!(agent_id = %self.agent.id, "Compaction triggered by hook");
                let compacted =
                    Compactor::new(self.agent.compact.clone(), self.environment.clone())
                        .compact(context.clone(), false)?;
                if self
                    .agent
                    .compact
                    .is_effective(context, *token_count, &compacted)
                {
                    conversation.context = Some(compacted);
                } else {
                    debug!(agent_id = %self.agent.id, "Compaction postponed, it would free too little");
                }
            } else {
                debug!(agent_id = %self.agent.id, "Compaction not needed");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use forge_config::ForgeConfig;
    use forge_domain::{
        AgentId, ChatCompletionMessageFull, Compact, Context, ContextMessage, FinishReason,
        MessageEntry, ModelId, ProviderId, Role, TokenCount, ToolCallFull, ToolCallId, ToolResult,
        Usage,
    };
    use pretty_assertions::assert_eq;
    use serde_json::json;

    use super::*;
    use crate::agent::AgentExt;

    /// A run of an agent that reads files, with the order of the orchestrator:
    /// the hook runs before the response and its results are appended
    struct Run {
        handler: CompactionHandler,
        event: EventData<ResponsePayload>,
        conversation: Conversation,
        /// Number of parallel tool calls in each response
        calls: usize,
        steps: usize,
    }

    impl Run {
        fn new(compact: Compact, calls: usize) -> Self {
            use fake::{Fake, Faker};
            let agent = Agent::new(
                AgentId::new("test"),
                ProviderId::ANTHROPIC,
                ModelId::new("test-model"),
            )
            .compact(compact);
            let environment: Environment = Faker.fake();
            let response = ChatCompletionMessageFull {
                content: String::new(),
                thought_signature: None,
                reasoning: None,
                tool_calls: vec![],
                reasoning_details: None,
                usage: Usage::default(),
                finish_reason: Some(FinishReason::ToolCalls),
                phase: None,
            };
            let context = Context::default()
                .add_message(ContextMessage::system("s".repeat(20_000)))
                .add_message(ContextMessage::user("Do the task", None));

            Self {
                event: EventData::new(
                    agent.clone(),
                    ModelId::new("test-model"),
                    ResponsePayload::new(response),
                ),
                handler: CompactionHandler::new(agent, environment),
                conversation: Conversation::generate().context(context),
                calls,
                steps: 0,
            }
        }

        fn messages(&self) -> &[MessageEntry] {
            &self.conversation.context.as_ref().unwrap().messages
        }

        fn prompt(&mut self) {
            let context = self.conversation.context.take().unwrap();
            self.conversation.context =
                Some(context.add_message(ContextMessage::user("Go on", None)));
        }

        /// Appends a response with its tool results of 500 tokens each
        fn append(&mut self) {
            self.steps += 1;
            let records = (0..self.calls)
                .map(|call| {
                    let id = ToolCallId::new(format!("{}-{call}", self.steps));
                    let path = format!("/src/{}-{call}.rs", self.steps);
                    (
                        ToolCallFull::new("read")
                            .call_id(id.clone())
                            .arguments(json!({ "file_path": path })),
                        ToolResult::new("read")
                            .call_id(id)
                            .success("r".repeat(2_000)),
                    )
                })
                .collect();
            let context = self.conversation.context.take().unwrap();
            self.conversation.context =
                Some(context.append_message("", None, None, None, Usage::default(), records, None));
        }

        /// Runs the hook and returns whether it compacted the context
        async fn hook(&mut self) -> bool {
            let before = self.conversation.context.clone();
            self.handler
                .handle(&self.event, &mut self.conversation)
                .await
                .unwrap();
            self.conversation.context != before
        }

        /// Runs a number of responses and returns those with a compaction
        async fn responses(&mut self, count: usize) -> Vec<usize> {
            let mut compactions = vec![];
            for response in 1..=count {
                if self.hook().await {
                    compactions.push(response);
                }
                self.append();
            }
            compactions
        }
    }

    /// Number of messages at the end that are the same in both lists, apart
    /// from their usage, which a compaction moves to the summary
    fn kept(before: &[MessageEntry], after: &[MessageEntry]) -> usize {
        before
            .iter()
            .rev()
            .zip(after.iter().rev())
            .take_while(|(before, after)| before.message == after.message)
            .count()
    }

    /// Checks that every tool result follows its call and no call lost one
    fn has_complete_tool_calls(messages: &[MessageEntry]) -> bool {
        let mut open: Vec<Option<ToolCallId>> = vec![];
        for message in messages {
            match &**message {
                ContextMessage::Tool(result) => {
                    let Some(index) = open.iter().position(|id| *id == result.call_id) else {
                        return false;
                    };
                    open.remove(index);
                }
                ContextMessage::Text(text) => {
                    if !open.is_empty() {
                        return false;
                    }
                    open.extend(
                        text.tool_calls
                            .iter()
                            .flatten()
                            .map(|call| call.call_id.clone()),
                    );
                }
                ContextMessage::Image(_) => {}
            }
        }
        open.is_empty()
    }

    fn intervals(compactions: &[usize]) -> Vec<usize> {
        compactions
            .iter()
            .zip(compactions.iter().skip(1))
            .map(|(previous, next)| next - previous)
            .collect()
    }

    /// Settings as the application builds them for an agent without own values
    fn fixture_configured(retention: usize, eviction: f64) -> Compact {
        let config = ForgeConfig::default().compact(
            forge_config::Compact::default()
                .retention_window(retention)
                .eviction_window(forge_config::Percentage::new(eviction).unwrap())
                .message_threshold(200_usize)
                .token_threshold(100_000_usize),
        );
        Agent::new(
            AgentId::new("test"),
            ProviderId::ANTHROPIC,
            ModelId::new("test-model"),
        )
        .apply_config(&config)
        .compact
    }

    #[tokio::test]
    async fn test_one_prompt_with_200_messages_keeps_the_configured_windows() {
        let mut actual = vec![];
        for (retention, eviction) in [(6, 0.2), (6, 0.5), (6, 1.0), (0, 1.0), (150, 0.5)] {
            let mut fixture = Run::new(fixture_configured(retention, eviction), 1);
            (0..99).for_each(|_| fixture.append());
            let before = fixture.messages().to_vec();
            assert_eq!(before.len(), 200);

            fixture.hook().await;
            actual.push(kept(&before, fixture.messages()));
        }

        let expected = vec![160, 100, 6, 0, 150];
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_reported_usage_starts_one_compaction() {
        // The estimate of the messages stays far below the limit
        let mut fixture = Run::new(fixture_configured(6, 0.5), 1);
        (0..95).for_each(|_| fixture.append());
        let context = fixture.conversation.context.as_mut().unwrap();
        let answer = context
            .messages
            .iter_mut()
            .rfind(|entry| entry.has_role(Role::Assistant))
            .unwrap();
        answer.usage = Some(Usage {
            total_tokens: TokenCount::Actual(120_000),
            ..Default::default()
        });

        // The usage from before the compaction must not start another one
        let actual = [fixture.hook().await, fixture.hook().await];

        let expected = [true, false];
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_compactions_are_spaced_for_every_limit() {
        let windows = Compact::new()
            .retention_window(6_usize)
            .eviction_window(0.2);
        let mut actual = vec![];
        for (limits, system) in [
            (windows.clone().message_threshold(200_usize), 20_000),
            (windows.clone().token_threshold(30_000_usize), 20_000),
            // The system prompt alone exceeds the limit
            (windows.clone().token_threshold(30_000_usize), 140_000),
        ] {
            let mut fixture = Run::new(limits, 1);
            fixture.conversation.context = Some(
                Context::default()
                    .add_message(ContextMessage::system("s".repeat(system)))
                    .add_message(ContextMessage::user("Do the task", None)),
            );
            let compactions = fixture.responses(400).await;
            // The second summary takes over the fixed text of the first one, so
            // the first gap can be shorter
            let shortest = intervals(&compactions).into_iter().skip(1).min().unwrap();
            actual.push(shortest >= 5);
        }

        let expected = vec![true, true, true];
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_turn_limit_ignores_a_single_prompt() {
        // The only prompt reaches this limit, and a summary would replace no
        // turn
        let fixture = Compact::new()
            .retention_window(6_usize)
            .eviction_window(0.5)
            .turn_threshold(1_usize);

        let actual = Run::new(fixture, 1).responses(100).await;

        let expected: Vec<usize> = vec![];
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_repeated_compactions_keep_recent_messages_and_tool_calls() {
        let mut fixture = Run::new(fixture_configured(6, 0.5), 3);
        let mut actual = vec![];

        for response in 0..400 {
            let before = fixture.messages().to_vec();
            if fixture.hook().await {
                actual.push(response);
                let after = fixture.messages();
                assert!(kept(&before, after) >= before.len() / 3);
            }
            assert!(has_complete_tool_calls(fixture.messages()));
            fixture.append();
        }

        assert!(actual.len() > 5);
        assert!(intervals(&actual).iter().all(|responses| *responses >= 5));
    }

    #[tokio::test]
    async fn test_turn_limit_compacts_at_most_once_per_prompt() {
        let compact = Compact::new()
            .retention_window(6_usize)
            .eviction_window(0.5)
            .turn_threshold(5_usize);
        let mut fixture = Run::new(compact, 1);
        let mut actual = vec![];

        for _ in 0..30 {
            actual.push(fixture.responses(10).await.len());
            fixture.prompt();
        }

        assert!(actual.iter().all(|compactions| *compactions <= 1));
        assert!(actual.contains(&1));
    }

    #[tokio::test]
    async fn test_on_turn_end_compacts_once_per_prompt() {
        let compact = Compact::new()
            .retention_window(6_usize)
            .eviction_window(0.5)
            .on_turn_end(true);
        let mut fixture = Run::new(compact, 1);

        let mut actual = vec![];
        for _ in 0..3 {
            actual.push(fixture.responses(10).await);
            fixture.prompt();
        }

        let expected = vec![vec![], vec![1], vec![1]];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_manual_compaction_uses_only_the_retention_window() {
        let mut fixture = Run::new(fixture_configured(6, 0.2), 1);
        (0..99).for_each(|_| fixture.append());
        let before = fixture.messages().to_vec();
        let compactor = Compactor::new(
            fixture_configured(6, 0.2),
            fixture.handler.environment.clone(),
        );

        let compacted = compactor
            .compact(fixture.conversation.context.clone().unwrap(), true)
            .unwrap();
        let actual = kept(&before, &compacted.messages);

        let expected = 6;
        assert_eq!(actual, expected);
    }
}
