use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bytes::Bytes;
use forge_app::domain::{McpTrustResponse, McpTrustStore};
use forge_app::{FileInfoInfra, FileReaderInfra, FileWriterInfra, UserInfra};
use strum_macros::Display;
use tokio::sync::Mutex;

/// Choices of a trust question that has a longer text.
#[derive(Clone, Display)]
enum TrustChoice {
    #[strum(to_string = "{0}")]
    Answer(McpTrustResponse),
    #[strum(to_string = "Show commands")]
    ShowCommands,
}

/// Text shown with a trust question.
pub struct TrustDetails {
    /// Text that is always shown
    pub text: String,
    /// Text that replaces it when the user asks for the commands. Without it,
    /// the question does not offer that.
    pub commands: Option<String>,
}

/// Asks the user whether a file of the project may be used, and remembers the
/// answer for exactly this content of the file.
pub struct TrustGate<I> {
    infra: Arc<I>,
    /// Files whose trust prompt was closed without an answer. They are not
    /// used, and the question is not repeated until the next start. The lock is
    /// held during the prompt, so it appears only once.
    unanswered: Mutex<HashSet<(PathBuf, String)>>,
}

impl<I> TrustGate<I> {
    /// Creates a gate that has not asked anything yet.
    pub fn new(infra: Arc<I>) -> Self {
        Self { infra, unanswered: Default::default() }
    }
}

impl<I: FileInfoInfra + FileReaderInfra + FileWriterInfra + UserInfra> TrustGate<I> {
    /// Returns the saved answer for a file, or asks the user if there is none.
    /// Without an answer, for example when there is no terminal, the result is
    /// `None` and nothing is saved.
    ///
    /// # Arguments
    ///
    /// * `store_path` - File in which the answers are saved
    /// * `path` - The file in question
    /// * `hash` - Cryptographic hash of its content
    /// * `question` - The question
    /// * `details` - Creates the text shown with the question. Its argument is
    ///   whether an earlier version of the file was accepted.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be read or written, or when the question or
    /// its text cannot be shown.
    pub async fn check(
        &self,
        store_path: &Path,
        path: &Path,
        hash: String,
        question: &str,
        details: impl FnOnce(bool) -> anyhow::Result<TrustDetails> + Send,
    ) -> anyhow::Result<Option<McpTrustResponse>> {
        let mut unanswered = self.unanswered.lock().await;
        let mut store = self.read_store(store_path).await?;

        // Skip the prompt if there is an answer for exactly this content
        if let Some(answer) = find_answer(&store, path, &hash) {
            return Ok(Some(answer));
        }

        let key = (path.to_path_buf(), hash.clone());
        if unanswered.contains(&key) {
            return Ok(None);
        }

        let details = details(store.has_accepted_version(path))?;
        let answer = self.ask(question, details).await?;
        match answer {
            Some(McpTrustResponse::Accept) => store.remember(path.to_path_buf(), hash),
            Some(McpTrustResponse::Reject) => store.reject(path.to_path_buf(), hash),
            None => {
                tracing::warn!(path = %path.display(), "File ignored: the trust question was not answered");
                unanswered.insert(key);
                return Ok(None);
            }
        }
        let content = serde_json::to_string_pretty(&store)?;
        self.infra.write(store_path, Bytes::from(content)).await?;
        Ok(answer)
    }

    /// Returns the saved answer for a file and never asks the user.
    ///
    /// # Arguments
    ///
    /// * `store_path` - File in which the answers are saved
    /// * `path` - The file in question
    /// * `hash` - Cryptographic hash of its content
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be read.
    pub async fn saved_answer(
        &self,
        store_path: &Path,
        path: &Path,
        hash: &str,
    ) -> anyhow::Result<Option<McpTrustResponse>> {
        let store = self.read_store(store_path).await?;
        Ok(find_answer(&store, path, hash))
    }

    /// Asks the question, and once more with the commands if the user wants to
    /// see them.
    async fn ask(
        &self,
        question: &str,
        details: TrustDetails,
    ) -> anyhow::Result<Option<McpTrustResponse>> {
        let answers = [McpTrustResponse::Accept, McpTrustResponse::Reject].map(TrustChoice::Answer);
        let mut options = answers.to_vec();
        if details.commands.is_some() {
            options.push(TrustChoice::ShowCommands);
        }
        let mut choice = self
            .infra
            .select_one_with_details(question, &details.text, options)
            .await?;
        if let (Some(TrustChoice::ShowCommands), Some(commands)) = (&choice, &details.commands) {
            choice = self
                .infra
                .select_one_with_details(question, commands, answers.to_vec())
                .await?;
        }
        Ok(choice.and_then(|choice| match choice {
            TrustChoice::Answer(answer) => Some(answer),
            TrustChoice::ShowCommands => None,
        }))
    }

    /// Reads the saved answers. The store is empty if the file is absent or
    /// has another format.
    async fn read_store(&self, path: &Path) -> anyhow::Result<McpTrustStore> {
        if !self.infra.is_file(path).await.unwrap_or(false) {
            return Ok(McpTrustStore::default());
        }
        let content = self.infra.read_utf8(path).await?;
        Ok(serde_json::from_str(&content).unwrap_or_default())
    }
}

fn find_answer(store: &McpTrustStore, path: &Path, hash: &str) -> Option<McpTrustResponse> {
    if store.is_trusted(path, hash) {
        Some(McpTrustResponse::Accept)
    } else if store.is_rejected(path, hash) {
        Some(McpTrustResponse::Reject)
    } else {
        None
    }
}

/// Builds a text that shows a file with a trust question.
///
/// # Arguments
///
/// * `path` - Path of the file
/// * `advice` - When the user should accept the file
/// * `content` - What the file adds, for the user to judge
/// * `changed` - Whether an earlier version of the file was accepted
pub fn trust_details(path: &Path, advice: &str, content: &str, changed: bool) -> String {
    let notice = if changed {
        "This file has changed since you accepted it."
    } else {
        "This file is new."
    };
    format!(
        "{notice}\n{advice}\n{}\n\n{}",
        escape_invisible(&path.display().to_string().replace('\n', "\\n")),
        escape_invisible(content)
    )
}

/// Replaces control and invisible characters, except line breaks, with their
/// escape sequences, so that a text cannot hide or reorder what is shown.
pub fn escape_invisible(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '\n' | '"' | '\'' | '\\' => ch.to_string(),
            _ => ch.escape_debug().to_string(),
        })
        .collect()
}
