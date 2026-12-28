use std::collections::VecDeque;
use std::time::Duration;

use tokio::time::Instant;

use crate::{ChatCompletionMessage, ToolCall};

/// Time that the live speed looks back.
const WINDOW: Duration = Duration::from_secs(5);
/// A shorter time says nothing about the speed.
const MIN_DURATION: Duration = Duration::from_millis(500);
/// Characters of a token in an estimate, as for the size of the context.
const CHARS_PER_TOKEN: f64 = 4.0;
/// With more reported than estimated tokens than this, most of the answer was
/// not generated in the measured time, for example hidden reasoning.
const MAX_REPORTED_RATIO: f64 = 5.0;

/// Speed at which a model generates an answer, in tokens per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GenerationSpeed {
    /// Estimate over the last seconds of an answer that is being generated.
    Live(f64),
    /// Reported tokens of a complete answer divided by the time from its first
    /// to its last token.
    Exact(f64),
}

/// Measures the speed of one answer. The time is passed in with every call.
#[derive(Debug, Default)]
pub(crate) struct SpeedMeter {
    /// Time of the first and of the last generated text.
    generated: Option<(Instant, Instant)>,
    /// Characters after the first chunk, which was generated before the
    /// measured time.
    chars: usize,
    /// Time and characters of the chunks within the window.
    recent: VecDeque<(Instant, usize)>,
}

impl SpeedMeter {
    /// Adds the generated text of a chunk; chunks without text do not count.
    pub(crate) fn record(&mut self, message: &ChatCompletionMessage, now: Instant) {
        let chars = generated_chars(message);
        if chars == 0 {
            return;
        }
        match &mut self.generated {
            Some((_, last)) => {
                *last = now;
                self.chars += chars;
                self.recent.push_back((now, chars));
            }
            None => self.generated = Some((now, now)),
        }
        self.forget_old_chunks(now);
    }

    /// Returns whether the model has started to generate.
    pub(crate) fn has_started(&self) -> bool {
        self.generated.is_some()
    }

    /// Estimates the speed over the last seconds, or returns `None` while it is
    /// not known or nothing is generated.
    pub(crate) fn live(&mut self, now: Instant) -> Option<GenerationSpeed> {
        self.forget_old_chunks(now);
        let (first, _) = self.generated?;
        let duration = now.duration_since(first).min(WINDOW);
        let chars: usize = self.recent.iter().map(|(_, chars)| chars).sum();
        (duration >= MIN_DURATION && chars > 0).then_some(GenerationSpeed::Live(
            chars as f64 / CHARS_PER_TOKEN / duration.as_secs_f64(),
        ))
    }

    /// Returns the speed of the complete answer, or `None` when it is not
    /// known, for example for an answer in one piece.
    ///
    /// # Arguments
    ///
    /// * `tokens` - Generated tokens that the provider reported
    pub(crate) fn exact(&self, tokens: usize) -> Option<GenerationSpeed> {
        let (first, last) = self.generated?;
        let duration = last.duration_since(first);
        let tokens = tokens as f64;
        let is_plausible = tokens <= self.chars as f64 / CHARS_PER_TOKEN * MAX_REPORTED_RATIO;
        (duration >= MIN_DURATION && tokens > 0.0 && is_plausible)
            .then_some(GenerationSpeed::Exact(tokens / duration.as_secs_f64()))
    }

    fn forget_old_chunks(&mut self, now: Instant) {
        while self
            .recent
            .front()
            .is_some_and(|(time, _)| now.duration_since(*time) >= WINDOW)
        {
            self.recent.pop_front();
        }
    }
}

/// Counts the characters of the text, the reasoning and the tool calls.
fn generated_chars(message: &ChatCompletionMessage) -> usize {
    let text = [&message.content, &message.reasoning]
        .into_iter()
        .flatten()
        .map(|content| content.as_str().chars().count())
        .sum::<usize>();
    let tool_calls = message
        .tool_calls
        .iter()
        .map(|tool_call| match tool_call {
            ToolCall::Full(call) => {
                let arguments = call.arguments.clone().into_string();
                call.name.as_str().chars().count() + arguments.chars().count()
            }
            ToolCall::Part(part) => {
                let name = part.name.as_ref().map_or(0, |n| n.as_str().chars().count());
                name + part.arguments_part.chars().count()
            }
        })
        .sum::<usize>();
    text + tool_calls
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{Content, ToolCallPart};

    fn text(chars: usize) -> ChatCompletionMessage {
        ChatCompletionMessage::default().content(Content::part("x".repeat(chars)))
    }

    /// Records a message every 100 ms, the first one at `start`.
    fn fixture(message: ChatCompletionMessage, count: u32, start: Instant) -> SpeedMeter {
        let mut meter = SpeedMeter::default();
        for index in 0..count {
            meter.record(&message, start + Duration::from_millis(100) * index);
        }
        meter
    }

    #[test]
    fn test_live_speed_of_text_reasoning_and_tool_arguments() {
        let start = Instant::now();
        let chunk = "x".repeat(24);
        let messages = [
            text(24),
            ChatCompletionMessage::default().reasoning(Content::part(chunk.clone())),
            ChatCompletionMessage::default()
                .add_tool_call(ToolCallPart::default().arguments_part(chunk)),
        ];

        let actual = messages
            .map(|message| fixture(message, 21, start).live(start + Duration::from_secs(2)));

        // 24 characters are 6 tokens, ten times per second
        let expected = [Some(GenerationSpeed::Live(60.0)); 3];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_live_speed_covers_only_the_last_seconds() {
        let start = Instant::now();
        let mut fixture = fixture(text(400), 11, start);
        for index in 0..60 {
            let time = start + Duration::from_secs(2) + Duration::from_millis(100) * index;
            fixture.record(&text(24), time);
        }

        let actual = fixture.live(start + Duration::from_millis(7_900));

        let expected = Some(GenerationSpeed::Live(60.0));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_live_speed_is_unknown_at_the_start_and_when_the_stream_stalls() {
        let start = Instant::now();
        let mut fixture = fixture(text(24), 21, start);

        let actual = [
            SpeedMeter::default().live(start),
            SpeedMeter::default().live(start + Duration::from_secs(9)),
            fixture.live(start + Duration::from_secs(9)),
        ];

        let expected = [None; 3];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_exact_speed_uses_the_reported_tokens() {
        let fixture = fixture(text(24), 21, Instant::now());

        let actual = fixture.exact(200);

        let expected = Some(GenerationSpeed::Exact(100.0));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_exact_speed_is_unknown_without_a_measured_time() {
        let start = Instant::now();
        let hidden_reasoning = 5_000;
        let mut one_piece = fixture(text(4_000), 1, start);
        one_piece.record(&ChatCompletionMessage::default(), start + WINDOW);

        let actual = [
            SpeedMeter::default().exact(100),
            one_piece.exact(1_000),
            fixture(text(24), 2, start).exact(12),
            fixture(text(24), 21, start).exact(0),
            fixture(text(24), 21, start).exact(hidden_reasoning),
        ];

        let expected = [None; 5];
        assert_eq!(actual, expected);
    }
}
