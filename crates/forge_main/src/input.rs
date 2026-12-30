use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use forge_api::Environment;

use crate::editor::{ForgeEditor, ReadResult};
use crate::live_input::prefixed_message;
use crate::model::{AppCommand, ForgeCommandManager};
use crate::prompt::ForgePrompt;

/// Console implementation for handling user input via command line.
pub struct Console {
    command: Arc<ForgeCommandManager>,
    editor: Mutex<ForgeEditor>,
    /// Whether a text after a colon and a space is a message
    is_colon_message: bool,
}

impl Console {
    /// Creates a new instance of `Console`. With `is_colon_message`, a text
    /// after a colon and a space is a message and not a command.
    pub fn new(
        env: Environment,
        custom_history_path: Option<PathBuf>,
        command: Arc<ForgeCommandManager>,
        is_colon_message: bool,
    ) -> Self {
        let editor = Mutex::new(ForgeEditor::new(env, custom_history_path, command.clone()));
        Self { command, editor, is_colon_message }
    }
}

impl Console {
    pub async fn prompt(&self, prompt: &mut ForgePrompt) -> anyhow::Result<AppCommand> {
        loop {
            let mut forge_editor = self.editor.lock().unwrap();
            let user_input = forge_editor.prompt(prompt)?;

            drop(forge_editor);
            match user_input {
                ReadResult::Continue => continue,
                ReadResult::Exit => return Ok(AppCommand::Exit),
                ReadResult::Empty => continue,
                ReadResult::Success(text) => {
                    return match prefixed_message(&text).filter(|_| self.is_colon_message) {
                        Some(message) if message.is_empty() => continue,
                        Some(message) => Ok(AppCommand::Message(message)),
                        None => self.command.parse(&text),
                    };
                }
                ReadResult::Message(text) => return Ok(AppCommand::Message(text)),
            }
        }
    }

    /// Sets the buffer content for the next prompt
    pub fn set_buffer(&self, content: String) {
        let mut editor = self.editor.lock().unwrap();
        editor.set_buffer(content);
    }
}
