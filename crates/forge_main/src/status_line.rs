use derive_setters::Setters;
use forge_domain::TokenCount;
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
}

impl StatusLine {
    /// Builds the parts in display order. The rank sets what a narrow terminal
    /// loses first: directory, branch, model, agent, compaction limit and at
    /// last the use of the context.
    pub fn parts(&self) -> Vec<StatusPart> {
        let model = match (&self.provider, &self.model) {
            (Some(provider), Some(model)) => Some(format!("{provider}/{model}")),
            (provider, model) => model.clone().or_else(|| provider.clone()),
        };

        [
            (self.agent.clone(), 4),
            (model, 3),
            (self.directory.clone(), 1),
            (self.branch.clone(), 2),
            (self.context(), 6),
            (self.compaction(), 5),
        ]
        .into_iter()
        .filter_map(|(text, rank)| {
            text.map(|text| StatusPart::new(escape_control_characters(&text), rank))
        })
        .collect()
    }

    fn context(&self) -> Option<String> {
        let tokens = match self.tokens.as_ref()? {
            TokenCount::Actual(count) => humanize_number(*count),
            TokenCount::Approx(count) => format!("~{}", humanize_number(*count)),
        };
        Some(match self.context_window {
            Some(window) => format!("ctx {tokens}/{}", humanize_number(window as usize)),
            None => format!("ctx {tokens}"),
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
    }

    #[test]
    fn test_parts_with_all_values() {
        let fixture = fixture();

        let actual = fixture.parts();

        let expected = vec![
            StatusPart::new("WISSETTY", 4),
            StatusPart::new("anthropic/claude-opus-5-6", 3),
            StatusPart::new("~/projects/app", 1),
            StatusPart::new("main", 2),
            StatusPart::new("ctx ~123.8k/1.0M", 6),
            StatusPart::new("compact at 185.0k (67%)", 5),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parts_leave_out_unknown_values() {
        let fixture = StatusLine::default()
            .agent("SAGE")
            .tokens(TokenCount::Actual(900));

        let actual = fixture.parts();

        let expected = vec![StatusPart::new("SAGE", 4), StatusPart::new("ctx 900", 6)];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parts_without_percentage_for_limit_zero() {
        let fixture = StatusLine::default()
            .tokens(TokenCount::Actual(900))
            .compaction_limit(0_usize);

        let actual = fixture.parts();

        let expected = vec![
            StatusPart::new("ctx 900", 6),
            StatusPart::new("compact at 0", 5),
        ];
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
