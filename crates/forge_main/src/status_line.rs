use std::collections::HashMap;

use derive_setters::Setters;
use forge_domain::{ConversationId, GenerationSpeed, TokenCount};
use forge_spinner::StatusPart;

use crate::ui::escape_control_characters;
use crate::utils::humanize_number;

/// Values of the status row below the spinner. Unknown values are left out.
#[derive(Debug, Default, Clone, PartialEq, Setters)]
#[setters(strip_option, into)]
pub struct StatusLine {
    /// Name of the active agent.
    pub agent: Option<String>,
    /// Provider of the agent.
    pub provider: Option<String>,
    /// Model of the agent.
    pub model: Option<String>,
    /// Working directory, formatted for display.
    pub directory: Option<String>,
    /// Git branch of the working directory.
    pub branch: Option<String>,
    /// Tokens in the context of the last request.
    pub tokens: Option<TokenCount>,
    /// Number of tokens at which the automatic compaction starts.
    pub compaction_limit: Option<usize>,
    /// Size of the context window of the model in tokens.
    pub context_window: Option<u64>,
    /// Tokens in the context and context window of each working subagent.
    pub subagents: HashMap<ConversationId, (TokenCount, Option<u64>)>,
    /// Speed of the current answer of the main agent, or of the last answer of
    /// any agent.
    pub speed: Option<GenerationSpeed>,
    /// Tokens per second of each subagent that is generating.
    pub generating: HashMap<ConversationId, f64>,
}

impl StatusLine {
    /// Builds the parts in display order. The rank sets what a narrow terminal
    /// loses first: directory, branch, model, speed, agent, compaction limit,
    /// use of the context and at last the subagents, because the use of
    /// their context is the only one that changes while they work.
    pub fn parts(&self) -> Vec<StatusPart> {
        let model = match (&self.provider, &self.model) {
            (Some(provider), Some(model)) => Some(format!("{provider}/{model}")),
            (provider, model) => model.clone().or_else(|| provider.clone()),
        };

        [
            (self.agent.clone(), 5),
            (model, 3),
            (self.directory.clone(), 1),
            (self.branch.clone(), 2),
            (self.context(), 7),
            (self.compaction(), 6),
            (self.subagent_context(), 8),
            (self.generation_speed(), 4),
        ]
        .into_iter()
        .filter_map(|(text, rank)| {
            text.map(|text| StatusPart::new(escape_control_characters(&text), rank))
        })
        .collect()
    }

    /// Takes over the speed of a subagent. At the end of its answer it leaves
    /// the sum, and the speed of the answer stays until an agent generates
    /// again.
    ///
    /// # Arguments
    ///
    /// * `id` - Conversation of the subagent
    /// * `speed` - Its speed, `None` when it is not known
    pub fn set_subagent_speed(&mut self, id: ConversationId, speed: Option<GenerationSpeed>) {
        if let Some(GenerationSpeed::Live(speed)) = speed {
            self.generating.insert(id, speed);
        } else {
            self.generating.remove(&id);
            self.speed = speed;
        }
    }

    /// Removes a subagent that has ended.
    pub fn remove_subagent(&mut self, id: &ConversationId) {
        self.subagents.remove(id);
        self.generating.remove(id);
    }

    /// Removes all subagents.
    pub fn clear_subagents(&mut self) {
        self.subagents.clear();
        self.generating.clear();
    }

    fn context(&self) -> Option<String> {
        let tokens = self.tokens.as_ref()?;
        Some(format_context(tokens, self.context_window))
    }

    /// Number of working subagents and the largest of their contexts.
    fn subagent_context(&self) -> Option<String> {
        let (tokens, window) = self.subagents.values().max_by_key(|(tokens, _)| **tokens)?;
        let context = format_context(tokens, *window);
        Some(match self.subagents.len() {
            1 => format!("1 subagent · {context}"),
            count => format!("{count} subagents · max {context}"),
        })
    }

    /// Sum over the generating subagents and their average, otherwise the speed
    /// of the main agent or of the last answer. A speed that rounds to 0 is
    /// left out.
    fn generation_speed(&self) -> Option<String> {
        let count = self.generating.len();
        let sum: f64 = self.generating.values().sum();
        let (mark, speed) = match self.speed {
            _ if count > 0 => ("~", sum),
            Some(GenerationSpeed::Live(speed)) => ("~", speed),
            Some(GenerationSpeed::Exact(speed)) => ("", speed),
            None => return None,
        };
        let text = (speed.round() >= 1.0).then(|| format!("{mark}{speed:.0} tok/s"))?;
        Some(match count {
            0 | 1 => text,
            count => format!("{text} (~{:.0} per agent)", sum / count as f64),
        })
    }

    fn compaction(&self) -> Option<String> {
        let limit = self.compaction_limit?;
        let text = format!("compact at {}", humanize_number(limit));
        // Rounded to the nearest whole number; a limit of 0 has no percentage.
        let percentage = self.tokens.as_ref().and_then(|tokens| {
            (**tokens)
                .saturating_mul(100)
                .saturating_add(limit / 2)
                .checked_div(limit)
        });
        Some(match percentage {
            Some(percentage) => format!("{text} ({percentage}%)"),
            None => text,
        })
    }
}

/// Formats the use of a context; `~` marks an estimate.
fn format_context(tokens: &TokenCount, window: Option<u64>) -> String {
    let tokens = match tokens {
        TokenCount::Actual(count) => humanize_number(*count),
        TokenCount::Approx(count) => format!("~{}", humanize_number(*count)),
    };
    match window {
        Some(window) => format!("ctx {tokens}/{}", humanize_number(window as usize)),
        None => format!("ctx {tokens}"),
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn fixture() -> StatusLine {
        StatusLine::default()
            .agent("WISSETTY")
            .provider("anthropic")
            .model("claude-opus-5-6")
            .directory("~/projects/app")
            .branch("main")
            .tokens(TokenCount::Approx(123_844))
            .compaction_limit(185_000_usize)
            .context_window(1_000_000_u64)
            .speed(GenerationSpeed::Exact(62.0))
    }

    #[test]
    fn test_parts_with_all_values() {
        let fixture = fixture();

        let actual = fixture.parts();

        let expected = vec![
            StatusPart::new("WISSETTY", 5),
            StatusPart::new("anthropic/claude-opus-5-6", 3),
            StatusPart::new("~/projects/app", 1),
            StatusPart::new("main", 2),
            StatusPart::new("ctx ~123.8k/1.0M", 7),
            StatusPart::new("compact at 185.0k (67%)", 6),
            StatusPart::new("62 tok/s", 4),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parts_leave_out_unknown_values() {
        let fixture = StatusLine::default()
            .agent("SAGE")
            .tokens(TokenCount::Actual(900));

        let actual = fixture.parts();

        let expected = vec![StatusPart::new("SAGE", 5), StatusPart::new("ctx 900", 7)];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parts_without_percentage_for_limit_zero() {
        let fixture = StatusLine::default()
            .tokens(TokenCount::Actual(900))
            .compaction_limit(0_usize);

        let actual = fixture.parts();

        let expected = vec![
            StatusPart::new("ctx 900", 7),
            StatusPart::new("compact at 0", 6),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parts_show_the_largest_context_of_the_subagents() {
        let subagent = |tokens| (ConversationId::generate(), (tokens, Some(262_144)));
        let first = subagent(TokenCount::Actual(12_000));
        let second = subagent(TokenCount::Approx(182_400));

        let actual = [vec![first], vec![first, second]].map(|subagents| {
            StatusLine::default()
                .subagents(subagents.into_iter().collect::<HashMap<_, _>>())
                .parts()
        });

        let expected = [
            vec![StatusPart::new("1 subagent · ctx 12.0k/262.1k", 8)],
            vec![StatusPart::new("2 subagents · max ctx ~182.4k/262.1k", 8)],
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_speed_of_the_main_agent() {
        let fixture = [
            GenerationSpeed::Live(61.8),
            GenerationSpeed::Exact(62.3),
            GenerationSpeed::Live(0.2),
        ];

        let actual = fixture.map(|speed| StatusLine::default().speed(speed).parts());

        let expected = [
            vec![StatusPart::new("~62 tok/s", 4)],
            vec![StatusPart::new("62 tok/s", 4)],
            vec![],
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_speed_is_the_sum_and_average_of_the_generating_subagents() {
        let [first, second, third] = [(); 3].map(|_| ConversationId::generate());
        let live = |speed| Some(GenerationSpeed::Live(speed));
        let mut fixture = StatusLine::default().speed(GenerationSpeed::Exact(90.0));

        let actual = [
            (first, live(60.0)),
            (second, live(70.0)),
            (third, live(55.0)),
            // The end of an answer and a failed one
            (second, Some(GenerationSpeed::Exact(75.0))),
            (third, None),
            (first, Some(GenerationSpeed::Exact(64.0))),
        ]
        .map(|(id, speed)| {
            fixture.set_subagent_speed(id, speed);
            fixture.generation_speed().unwrap()
        });

        let expected = [
            "~60 tok/s",
            "~130 tok/s (~65 per agent)",
            "~185 tok/s (~62 per agent)",
            "~115 tok/s (~58 per agent)",
            "~60 tok/s",
            "64 tok/s",
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_speed_without_subagents_that_have_ended() {
        let [first, second] = [(); 2].map(|_| ConversationId::generate());
        let mut fixture = StatusLine::default()
            .speed(GenerationSpeed::Exact(90.0))
            .generating(HashMap::from([(first, 60.0), (second, 70.0)]));

        fixture.remove_subagent(&first);
        let one_left = fixture.generation_speed();
        fixture.clear_subagents();
        let actual = [one_left, fixture.generation_speed()];

        let expected = ["~70 tok/s", "90 tok/s"].map(|text| Some(text.to_string()));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parts_escape_control_characters() {
        let fixture = StatusLine::default().directory("/tmp/a\x1b[2Jb");

        let actual = fixture.parts();

        let expected = vec![StatusPart::new("/tmp/a\\u{1b}[2Jb", 1)];
        assert_eq!(actual, expected);
    }
}
