use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use bstr::ByteSlice;
use forge_select::{ForgeWidget, PreviewLayout, PreviewPlacement, SelectRow, preview_output};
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
        .preview(Some(preview_path))
        .preview_layout(PreviewLayout { placement: PreviewPlacement::Bottom, percent: 75 })
        .prompt()?
        .map(|row| row.raw))
}

/// Returns the entries of a directory or the start of a file.
fn preview_path(row: &SelectRow) -> String {
    let path = Path::new(&row.raw);
    if path.is_dir() {
        let mut list = Command::new("ls");
        list.args(["-la", "--color=always", "--"]).arg(path);
        // Windows has no `ls`
        return preview_output(&mut list).unwrap_or_else(|_| list_directory(path));
    }
    let mut bat = Command::new("bat");
    bat.args([
        "--color=always",
        "--style=numbers,changes",
        "--line-range=:500",
        "--",
    ])
    .arg(path);
    preview_output(&mut bat).unwrap_or_else(|_| read_start(path))
}

/// Returns the sorted names in a directory, one on each line.
fn list_directory(path: &Path) -> String {
    let mut names: Vec<String> = std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.join("\n")
}

/// Returns the first part of a file, or the reason why it cannot be read.
fn read_start(path: &Path) -> String {
    let mut content = Vec::new();
    match File::open(path).and_then(|file| file.take(64 * 1024).read_to_end(&mut content)) {
        Ok(_) => content.to_str_lossy().into_owned(),
        Err(error) => error.to_string(),
    }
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

    #[test]
    fn test_preview_of_a_file_with_special_characters() {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("it's $(a) file.txt");
        std::fs::write(&path, "content").unwrap();
        let path = path.to_string_lossy().into_owned();

        let actual = preview_path(&SelectRow::new(path.clone(), path));

        assert!(actual.contains("content"));
    }

    #[test]
    fn test_preview_without_programs() {
        let fixture = tempfile::tempdir().unwrap();
        std::fs::write(fixture.path().join("b.txt"), "content").unwrap();
        std::fs::create_dir(fixture.path().join("a b")).unwrap();

        let actual = (
            list_directory(fixture.path()),
            read_start(&fixture.path().join("b.txt")),
        );

        let expected = ("a b\nb.txt".to_string(), "content".to_string());
        assert_eq!(actual, expected);
    }
}
