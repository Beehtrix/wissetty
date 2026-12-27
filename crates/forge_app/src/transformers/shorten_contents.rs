use forge_domain::{ContextSummary, Role, SummaryMessage, SummaryTool, Transformer};

/// Longest message of the user in a summary, in characters
const MAX_USER_MESSAGE: usize = 2_000;

/// Longest shell command in a summary, in characters
const MAX_COMMAND: usize = 200;

/// Shortens long contents of a summary.
///
/// Long messages and answers of the user lose their middle, because the request
/// is mostly at the start or at the end. Long shell commands lose their end.
pub struct ShortenContents;

impl Transformer for ShortenContents {
    type Value = ContextSummary;

    fn transform(&mut self, mut summary: Self::Value) -> Self::Value {
        for block in summary.messages.iter_mut() {
            for content in block.contents.iter_mut() {
                match content {
                    SummaryMessage::Text(text) if block.role == Role::User => cut_middle(text),
                    SummaryMessage::ToolCall(call) => match &mut call.tool {
                        SummaryTool::Shell { command, .. } => cut_end(command),
                        SummaryTool::Followup { answer: Some(answer), .. } => cut_middle(answer),
                        _ => {}
                    },
                    SummaryMessage::Text(_) => {}
                }
            }
        }

        summary
    }
}

/// Replaces the middle of a text above the limit with a note. The result is
/// within the limit, so a later compaction does not cut it again.
fn cut_middle(text: &mut String) {
    let length = text.chars().count();
    if length <= MAX_USER_MESSAGE {
        return;
    }

    let note = "\n[... middle of the message left out ...]\n";
    let kept = MAX_USER_MESSAGE.saturating_sub(note.chars().count());
    let tail = kept / 2;
    let head = kept.saturating_sub(tail);
    *text = text
        .chars()
        .take(head)
        .chain(note.chars())
        .chain(text.chars().skip(length.saturating_sub(tail)))
        .collect();
}

/// Cuts a command above the limit and marks the cut
fn cut_end(command: &mut String) {
    if command.chars().count() > MAX_COMMAND {
        *command = command
            .chars()
            .take(MAX_COMMAND.saturating_sub(1))
            .chain(['…'])
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use forge_domain::{SummaryBlock, SummaryToolCall};
    use pretty_assertions::assert_eq;

    use super::*;

    fn fixture(user: &str, assistant: &str, command: &str) -> ContextSummary {
        ContextSummary::new(vec![
            SummaryBlock::new(Role::User, vec![SummaryMessage::content(user)]),
            SummaryBlock::new(
                Role::Assistant,
                vec![
                    SummaryMessage::content(assistant),
                    SummaryToolCall::shell(command).into(),
                ],
            ),
        ])
    }

    #[test]
    fn test_contents_at_the_limit_stay() {
        let fixture = fixture(&"ż".repeat(2_000), &"a".repeat(5_000), &"ż".repeat(200));

        let actual = ShortenContents.transform(fixture.clone());

        let expected = fixture;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_long_contents_are_cut_only_once() {
        let user = format!("{}{}", "ą".repeat(1_500), "ę".repeat(1_500));
        let setup = fixture(&user, "Done", &"ż".repeat(201));

        let actual = ShortenContents.transform(ShortenContents.transform(setup));

        let user = format!(
            "{}\n[... middle of the message left out ...]\n{}",
            "ą".repeat(979),
            "ę".repeat(979)
        );
        let expected = fixture(&user, "Done", &format!("{}…", "ż".repeat(199)));
        assert_eq!(actual, expected);
    }
}
