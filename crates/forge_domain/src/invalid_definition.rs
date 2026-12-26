use std::path::PathBuf;

use derive_setters::Setters;

/// An agent or command file that could not be parsed and was left out.
#[derive(Debug, Clone, PartialEq, Eq, Setters)]
#[setters(strip_option, into)]
pub struct InvalidDefinition {
    /// Path of the file
    pub path: PathBuf,

    /// Why the file could not be parsed
    pub reason: String,
}

impl InvalidDefinition {
    /// Creates an entry for a file that could not be parsed.
    ///
    /// # Arguments
    ///
    /// * `path` - Path of the file
    /// * `error` - The error from parsing it, kept as text with all its causes
    pub fn new(path: impl Into<PathBuf>, error: &anyhow::Error) -> Self {
        Self { path: path.into(), reason: format!("{error:#}") }
    }

    /// Name of the file without its extension. It stands for the ID or name of
    /// the definition, which cannot be read from an invalid file.
    pub fn name(&self) -> Option<&str> {
        self.path.file_stem().and_then(|stem| stem.to_str())
    }
}
