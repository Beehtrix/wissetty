use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use console::{measure_text_width, strip_ansi_codes};
use forge_api::Environment;
use nu_ansi_term::Style;
use rustyline::completion::{Completer, Pair};
use rustyline::config::{ColorMode, CompletionType, Config};
use rustyline::error::ReadlineError as RustyReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::{Hinter, HistoryHinter};
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{
    Cmd, ConditionalEventHandler, Context as RustylineContext, Editor, Event, EventContext,
    EventHandler, Helper, KeyCode, KeyEvent, Modifiers, Prompt as RustylinePrompt, RepeatCount,
};

use super::completer::InputCompleter;
use super::shell::paste::{is_long_paste, wrap_paths};
use crate::highlighter::ForgeHighlighter;
use crate::model::ForgeCommandManager;
use crate::prompt::ForgePrompt;

const HISTORY_CAPACITY: usize = 1024 * 1024;

/// Interactive terminal editor used by the Forge prompt.
pub struct ForgeEditor {
    editor: Editor<ForgeHelper, DefaultHistory>,
    history_file: PathBuf,
    pending_buffer: Option<String>,
    pastes: Arc<Mutex<LongPastes>>,
}

/// Remembers the long texts that were pasted, so that their file paths are not
/// attached when the line is sent. They are kept after that, because a line can
/// come back from the history.
#[derive(Debug, Default, PartialEq)]
struct LongPastes {
    /// The line and the cursor position before a paste that is not inserted yet
    before: Option<(String, usize)>,
    texts: Vec<String>,
}

impl LongPastes {
    /// Stores the line and the cursor position at the start of a paste.
    fn start(&mut self, line: &str, pos: usize) {
        self.before = Some((line.to_string(), pos));
    }

    /// Finds the text that a paste added to the line and stores it if it is
    /// long.
    fn finish(&mut self, line: &str) {
        let Some((before, pos)) = self.before.take() else {
            return;
        };
        let pasted = before
            .split_at_checked(pos)
            .and_then(|(left, right)| line.strip_prefix(left)?.strip_suffix(right))
            .map(str::trim);
        if let Some(pasted) = pasted
            && is_long_paste(pasted)
        {
            self.texts.push(pasted.to_string());
        }
    }

    /// Wraps the file paths of a line, except those in long pasted texts.
    fn wrap(&self, line: &str) -> String {
        let found = self
            .texts
            .iter()
            .find_map(|text| line.split_once(text).map(|parts| (text, parts)));
        match found {
            Some((text, (left, right))) => {
                format!("{}{text}{}", self.wrap(left), self.wrap(right))
            }
            None => wrap_paths(line),
        }
    }
}

/// Notes the start of a paste. The editor then inserts the text as usual.
struct PasteStart(Arc<Mutex<LongPastes>>);

impl ConditionalEventHandler for PasteStart {
    fn handle(&self, _: &Event, _: RepeatCount, _: bool, ctx: &EventContext) -> Option<Cmd> {
        self.0
            .lock()
            .expect("paste mutex poisoned")
            .start(ctx.line(), ctx.pos());
        None
    }
}

/// Result of reading one prompt interaction from the terminal.
#[derive(Debug, PartialEq, Eq)]
pub enum ReadResult {
    /// A prompt or a command
    Success(String),
    /// A prompt that starts with a path and must not be read as a command
    Message(String),
    Empty,
    Continue,
    Exit,
}

impl ForgeEditor {
    /// Creates a new interactive editor with history, completion, and
    /// highlighting.
    pub fn new(
        env: Environment,
        custom_history_path: Option<PathBuf>,
        manager: Arc<ForgeCommandManager>,
    ) -> Self {
        let history_file = env.history_path(custom_history_path.as_ref());
        let pastes = Arc::new(Mutex::new(LongPastes::default()));
        let helper = ForgeHelper::new(env.cwd, manager, pastes.clone());
        let config = Config::builder()
            .max_history_size(HISTORY_CAPACITY)
            .expect("rustyline history capacity should be valid")
            .completion_type(CompletionType::List)
            .completion_show_all_if_ambiguous(true)
            .color_mode(ColorMode::Forced)
            .enable_signals(true)
            .build();
        let mut editor = Editor::<ForgeHelper, DefaultHistory>::with_config(config)
            .expect("rustyline editor should initialize for an interactive terminal");
        editor.bind_sequence(
            KeyEvent(KeyCode::Enter, Modifiers::ALT),
            EventHandler::Simple(Cmd::Newline),
        );
        editor.bind_sequence(
            KeyEvent(KeyCode::Char('k'), Modifiers::CTRL),
            EventHandler::Simple(Cmd::ClearScreen),
        );
        editor.bind_sequence(
            KeyEvent(KeyCode::Char('K'), Modifiers::CTRL),
            EventHandler::Simple(Cmd::ClearScreen),
        );
        editor.bind_sequence(
            KeyEvent(KeyCode::BracketedPasteStart, Modifiers::NONE),
            EventHandler::Conditional(Box::new(PasteStart(pastes.clone()))),
        );
        editor.set_helper(Some(helper));
        let _ = editor.load_history(&history_file);
        Self { editor, history_file, pending_buffer: None, pastes }
    }

    fn normalize_result(&mut self, buffer: String) -> ReadResult {
        let result =
            normalize_result_text(buffer, &self.pastes.lock().expect("paste mutex poisoned"));
        if let ReadResult::Success(text) | ReadResult::Message(text) = &result {
            let _ = self.editor.add_history_entry(text.as_str());
            let _ = self.editor.save_history(&self.history_file);
        }
        result
    }

    /// Reads one logical input from the terminal.
    pub fn prompt(&mut self, prompt: &mut ForgePrompt) -> anyhow::Result<ReadResult> {
        let prompt_text = render_prompt(prompt);
        let initial = self.pending_buffer.take().unwrap_or_default();
        let readline = if initial.is_empty() {
            self.editor.readline(&prompt_text)
        } else {
            self.editor
                .readline_with_initial(&prompt_text, (&initial, ""))
        };
        prompt.refresh();

        match readline {
            Ok(buffer) => Ok(self.normalize_result(buffer)),
            Err(RustyReadlineError::Interrupted) => Ok(ReadResult::Continue),
            Err(RustyReadlineError::Eof) => Ok(ReadResult::Exit),
            Err(error) => Err(anyhow::anyhow!(ReadLineError(error))),
        }
    }

    /// Sets the buffer content to be pre-filled on the next prompt.
    pub fn set_buffer(&mut self, content: String) {
        self.pending_buffer = Some(content);
    }
}

#[derive(Debug, thiserror::Error)]
#[error("failed to read line from terminal: {0}")]
pub struct ReadLineError(RustyReadlineError);

fn normalize_result_text(buffer: String, pastes: &LongPastes) -> ReadResult {
    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        return ReadResult::Empty;
    }
    let text = pastes.wrap(trimmed);
    // Without the wrapping, the path at the start of a long paste would look
    // like a `/` command
    if text.starts_with('/') && wrap_paths(trimmed).starts_with("@[") {
        return ReadResult::Message(text);
    }
    ReadResult::Success(text)
}

fn render_prompt(prompt: &ForgePrompt) -> ResponsivePrompt {
    let left = prompt.render_prompt_left();
    let indicator = prompt.render_prompt_indicator();
    let right = prompt.render_prompt_right();
    let right = right.trim_start();

    // `raw` is what rustyline measures to position the cursor; `styled` is what
    // it prints. `raw` MUST be free of ANSI escapes: rustyline's Windows
    // console backend computes cursor columns by counting grapheme widths of
    // `raw` (it cannot interpret escape sequences and debug-asserts against
    // them), so any styling left in `raw` is counted as visible width and
    // pushes the cursor past where the text actually is. The left prompt and
    // indicator are styled via `nu_ansi_term`, so strip those codes for `raw`.
    // The right prompt is positioned off to the side with cursor save/restore
    // and is not part of the input-line geometry, so it is excluded from `raw`
    // entirely.
    if right.trim().is_empty() {
        let styled = format!("{left}{indicator}");
        let raw = strip_ansi_codes(&styled).into_owned();
        return ResponsivePrompt { raw, styled };
    }

    if let Some((first_line, remaining)) = left.split_once('\n') {
        let right = render_right_prompt(right);
        let raw = strip_ansi_codes(&format!("{first_line}\n{remaining}{indicator}")).into_owned();
        return ResponsivePrompt {
            raw,
            styled: format!("{first_line}{right}\n{remaining}{indicator}"),
        };
    }

    let right = render_right_prompt(right);
    let raw = strip_ansi_codes(&format!("{left}{indicator}")).into_owned();
    ResponsivePrompt { raw, styled: format!("{left}{right}{indicator}") }
}

fn render_right_prompt(right: &str) -> String {
    let width = measure_text_width(strip_ansi_codes(right).as_ref());
    format!("\x1b[s\x1b[999C\x1b[{width}D{right}\x1b[K\x1b[u")
}

struct ResponsivePrompt {
    raw: String,
    styled: String,
}

impl RustylinePrompt for ResponsivePrompt {
    fn raw(&self) -> &str {
        &self.raw
    }

    fn styled(&self) -> &str {
        &self.styled
    }
}

struct ForgeHelper {
    completer: Mutex<InputCompleter>,
    highlighter: ForgeHighlighter,
    hinter: HistoryHinter,
    pastes: Arc<Mutex<LongPastes>>,
}

impl ForgeHelper {
    fn new(
        cwd: PathBuf,
        command_manager: Arc<ForgeCommandManager>,
        pastes: Arc<Mutex<LongPastes>>,
    ) -> Self {
        Self {
            completer: Mutex::new(InputCompleter::new(cwd, command_manager)),
            highlighter: ForgeHighlighter,
            hinter: HistoryHinter {},
            pastes,
        }
    }
}

impl Helper for ForgeHelper {}

impl Completer for ForgeHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &RustylineContext<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let mut completer = self
            .completer
            .lock()
            .expect("input completer mutex poisoned");
        let suggestions = completer.complete(line, pos);
        let start = suggestions
            .iter()
            .map(|suggestion| suggestion.span.start)
            .min()
            .unwrap_or(pos);
        let pairs = suggestions
            .into_iter()
            .map(|suggestion| {
                let replacement = if suggestion.append_whitespace {
                    format!("{} ", suggestion.value)
                } else {
                    suggestion.value
                };
                Pair { display: replacement.clone(), replacement }
            })
            .collect();
        Ok((start, pairs))
    }
}

impl Hinter for ForgeHelper {
    type Hint = String;

    fn hint(&self, line: &str, pos: usize, ctx: &RustylineContext<'_>) -> Option<Self::Hint> {
        // The editor asks for a hint after each change of the line
        self.pastes
            .lock()
            .expect("paste mutex poisoned")
            .finish(line);
        self.hinter.hint(line, pos, ctx)
    }
}

impl Highlighter for ForgeHelper {
    fn highlight<'l>(&self, line: &'l str, pos: usize) -> Cow<'l, str> {
        let styled = self.highlighter.highlight(line, pos);
        if styled.buffer.is_empty() {
            return Cow::Borrowed(line);
        }

        let default_style = Style::new();
        let mut rendered = String::with_capacity(line.len());
        for (style, text) in styled.buffer {
            if style == default_style {
                rendered.push_str(&text);
            } else {
                rendered.push_str(&style.paint(text).to_string());
            }
        }
        Cow::Owned(rendered)
    }

    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        Cow::Owned(Style::new().dimmed().paint(hint).to_string())
    }
}

impl Validator for ForgeHelper {}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_normalize_result_wraps_existing_pasted_path() {
        let fixture = "/usr/bin/env".to_string();

        let actual = normalize_result_text(fixture, &LongPastes::default());

        let expected = ReadResult::Success("@[/usr/bin/env]".to_string());
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_normalize_result_keeps_paths_of_a_long_paste() {
        let log = "error in /usr/bin/env\nand in /usr/bin/env";
        let mut fixture = LongPastes::default();
        fixture.start("see  now", 4);
        fixture.finish(&format!("see {log}\n now"));
        // A dropped file and typed text are not long
        let line = format!("see {log}\n now /usr/bin/env");
        fixture.start(&format!("see {log}\n now "), log.len() + 10);
        fixture.finish(&line);
        fixture.finish(&format!("{line} typed"));

        let actual = normalize_result_text(line, &fixture);

        let expected = ReadResult::Success(format!("see {log}\n now @[/usr/bin/env]"));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_normalize_result_reads_a_long_paste_with_a_path_first_as_message() {
        let log = "/usr/bin/env failed\nin two lines";
        let command = "/review the text\nin two lines";
        let mut fixture = LongPastes::default();
        for paste in [log, command] {
            fixture.start("", 0);
            fixture.finish(paste);
        }

        let actual = [log, command].map(|line| normalize_result_text(line.to_string(), &fixture));

        let expected = [
            ReadResult::Message(log.to_string()),
            ReadResult::Success(command.to_string()),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_render_prompt_raw_has_no_ansi_escapes() {
        use std::path::PathBuf;

        use forge_api::{AgentId, ModelId};

        // rustyline measures `raw()` to position the cursor and, on Windows,
        // cannot interpret ANSI escapes (it counts their bytes as visible
        // columns). `raw()` must therefore be free of escape sequences even
        // though the visible prompt is styled.
        let mut prompt = ForgePrompt::new(PathBuf::from("project"), AgentId::default());
        prompt.model(ModelId::new("anthropic/claude-opus-4"));

        let rendered = render_prompt(&prompt);

        assert!(
            !rendered.raw.contains('\u{1b}'),
            "raw prompt must not contain ANSI escape sequences: {:?}",
            rendered.raw
        );
        // The styled prompt, by contrast, does carry styling for display.
        assert!(rendered.styled.contains('\u{1b}'));
    }
}
