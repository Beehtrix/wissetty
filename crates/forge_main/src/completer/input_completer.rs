use std::path::{Path, PathBuf};
use std::sync::Arc;

use forge_select::{ForgeWidget, PreviewLayout, PreviewPlacement, SelectRow};
use forge_walker::Walker;

use crate::completer::CommandCompleter;
use crate::completer::search_term::{SearchTerm, Span};
use crate::model::ForgeCommandManager;

/// Lists the files and directories of a workspace, without those ignored by
/// Git. A workspace that cannot be read counts as empty.
///
/// # Arguments
///
/// * `cwd` - Directory to list
pub fn list_workspace_files(cwd: &Path) -> Vec<String> {
    Walker::max_all()
        .cwd(cwd.to_path_buf())
        .get_blocking()
        .unwrap_or_default()
        .into_iter()
        .map(|file| file.path)
        .collect()
}

/// Opens the file picker. Returns nothing when the list is empty or the user
/// cancels.
///
/// # Arguments
///
/// * `files` - Paths to choose from
/// * `query` - Initial search text
///
/// # Errors
///
/// Fails when the picker cannot use the terminal.
pub fn select_workspace_file(
    files: Vec<String>,
    query: Option<String>,
) -> anyhow::Result<Option<String>> {
    if files.is_empty() {
        return Ok(None);
    }

    let has_bat = std::process::Command::new("bat")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok();
    let cat_cmd = if has_bat {
        "bat --color=always --style=numbers,changes --line-range=:500"
    } else {
        "cat"
    };

    let preview_cmd = format!(
        "if [ -d {{}} ]; then ls -la --color=always {{}} 2>/dev/null || ls -la {{}}; else {cat_cmd} {{}}; fi"
    );
    let rows: Vec<SelectRow> = files
        .into_iter()
        .map(|path| SelectRow {
            raw: path.clone(),
            display: path.clone(),
            search: path.clone(),
            fields: vec![path],
        })
        .collect();

    Ok(ForgeWidget::select_rows("File ❯ ", rows)
        .query(Some(query.unwrap_or_default()))
        .preview(Some(preview_cmd))
        .preview_layout(PreviewLayout { placement: PreviewPlacement::Bottom, percent: 75 })
        .prompt()?
        .map(|row| row.raw))
}

pub struct InputCompleter {
    cwd: PathBuf,
    command: CommandCompleter,
}

pub struct InputSuggestion {
    pub value: String,
    pub span: Span,
    pub append_whitespace: bool,
}

impl InputCompleter {
    pub fn new(cwd: PathBuf, command_manager: Arc<ForgeCommandManager>) -> Self {
        Self { cwd, command: CommandCompleter::new(command_manager) }
    }

    pub fn complete(&mut self, line: &str, pos: usize) -> Vec<InputSuggestion> {
        if line.starts_with('/') || line.starts_with(':') {
            // if the line starts with '/' or ':' it's probably a command, so we
            // delegate to the command completer.
            let result = self.command.complete(line, pos);
            if !result.is_empty() {
                return result;
            }
        }

        if let Some(query) = SearchTerm::new(line, pos).process() {
            let initial_text = if !query.term.is_empty() {
                Some(query.term.to_string())
            } else {
                None
            };

            if let Ok(Some(selected)) =
                select_workspace_file(list_workspace_files(&self.cwd), initial_text)
            {
                let value = format!("[{}]", selected);
                return vec![InputSuggestion {
                    value,
                    span: Span::new(query.span.start, query.span.end),
                    append_whitespace: true,
                }];
            }
        }

        vec![]
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_list_workspace_files() {
        let fixture = tempfile::tempdir().unwrap();
        std::fs::write(fixture.path().join("a.txt"), "test").unwrap();

        let actual = list_workspace_files(fixture.path());

        let expected = vec!["a.txt".to_string()];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_select_from_no_files() {
        let fixture = tempfile::tempdir().unwrap();

        let actual = select_workspace_file(list_workspace_files(fixture.path()), None).unwrap();

        let expected = None;
        assert_eq!(actual, expected);
    }
}
