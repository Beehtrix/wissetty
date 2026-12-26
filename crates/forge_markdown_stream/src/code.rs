//! Code block rendering with syntax highlighting and line wrapping.

use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::as_24_bit_terminal_escaped;

use crate::utils::{ThemeMode, detect_theme_mode};

const RESET: &str = "\x1b[0m";

/// Columns kept free next to the code
const RESERVED_WIDTH: usize = 4;

/// Splits a line of code that is wider than the available width.
///
/// Lines are split between characters and not at word boundaries. Only the
/// first part keeps the indentation.
///
/// # Arguments
/// * `text` - The line of code
/// * `width` - The width in characters, including the indentation
///
/// Returns the number of indentation characters and the parts of the line.
fn code_wrap(text: &str, width: usize) -> (usize, Vec<String>) {
    let indent = text.chars().take_while(|c| c.is_whitespace()).count();
    let content: Vec<char> = text.chars().skip(indent).collect();
    let available = width.saturating_sub(RESERVED_WIDTH + indent);

    if available == 0 || content.len() <= available {
        return (indent, vec![text.to_string()]);
    }

    let mut lines: Vec<String> = content
        .chunks(available)
        .map(|part| part.iter().collect())
        .collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if let Some(first) = lines.first_mut() {
        first.insert_str(0, &" ".repeat(indent));
    }

    (indent, lines)
}

/// Code block highlighter using syntect.
pub struct CodeHighlighter {
    syntax_set: SyntaxSet,
    theme_set: ThemeSet,
    theme_mode: ThemeMode,
}

impl Default for CodeHighlighter {
    fn default() -> Self {
        Self {
            syntax_set: SyntaxSet::load_defaults_newlines(),
            theme_set: ThemeSet::load_defaults(),
            theme_mode: detect_theme_mode(),
        }
    }
}

impl CodeHighlighter {
    /// Highlight a single line of code.
    fn highlight_line(&self, line: &str, language: Option<&str>) -> String {
        let syntax = language
            .and_then(|lang| self.syntax_set.find_syntax_by_token(lang))
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text());

        let theme_name = match self.theme_mode {
            ThemeMode::Dark => "base16-ocean.dark",
            ThemeMode::Light => "InspiredGitHub",
        };
        let theme = self.theme_set.themes.get(theme_name).unwrap_or_else(|| {
            // Fallback to base16-ocean.dark if theme not found
            self.theme_set
                .themes
                .get("base16-ocean.dark")
                .expect("Default theme should exist")
        });
        let mut highlighter = HighlightLines::new(syntax, theme);

        match highlighter.highlight_line(line, &self.syntax_set) {
            Ok(ranges) => as_24_bit_terminal_escaped(&ranges[..], false),
            Err(_) => line.to_string(),
        }
    }

    /// Render a code line with margin, wrapping if needed.
    ///
    /// Returns multiple lines if the code exceeds the available width.
    pub fn render_code_line(
        &self,
        line: &str,
        language: Option<&str>,
        margin: &str,
        width: usize,
    ) -> Vec<String> {
        let (indent, wrapped_lines) = code_wrap(line, width);

        let mut result = Vec::new();

        for (i, code_line) in wrapped_lines.iter().enumerate() {
            let highlighted = self.highlight_line(code_line, language);

            // Add continuation indent for wrapped lines
            let line_indent = if i == 0 {
                ""
            } else {
                &"  ".repeat(indent.min(4) / 2 + 1)
            };

            result.push(format!("{}{}{}{}", margin, line_indent, highlighted, RESET));
        }

        if result.is_empty() {
            result.push(format!("{}{}", margin, RESET));
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::code_wrap;

    #[test]
    fn test_code_wrap_short_line() {
        let actual = code_wrap("    let x = 1;", 80);
        let expected = (4, vec!["    let x = 1;".to_string()]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_code_wrap_long_line() {
        let actual = code_wrap("  żółw界abcdef", 10);
        let expected = (
            2,
            vec!["  żółw".to_string(), "界abc".to_string(), "def".to_string()],
        );
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_code_wrap_drops_trailing_whitespace_lines() {
        let actual = code_wrap("abcd        ", 8);
        let expected = (0, vec!["abcd".to_string()]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_code_wrap_keeps_line_without_room() {
        let actual = code_wrap("abcdef", 4);
        let expected = (0, vec!["abcdef".to_string()]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_code_wrap_empty() {
        let actual = code_wrap("", 80);
        let expected = (0, vec![String::new()]);
        assert_eq!(actual, expected);
    }
}
