//! Protection of characters that the inline parser would drop.
//!
//! The parser of `streamdown-parser` drops a single `~` and every `*` and `_`
//! outside of code, also when they are no markup. That would turn `~/file` into
//! `/file` and `*.rs` into `.rs`.

use std::borrow::Cow;

use crate::emphasis::literal_markers;

/// Characters and what stands for them while they are protected. Unicode
/// reserves these code points for internal use, so they do not occur in text,
/// and they are as wide as the characters.
const PLACEHOLDERS: [(char, char); 3] = [('~', '\u{FDD0}'), ('*', '\u{FDD1}'), ('_', '\u{FDD2}')];

/// Replaces each `~`, `*` and `_` that is not markup with a placeholder.
///
/// Code fences, horizontal rules and list markers stay as they are. The
/// backslash of an escaped `*` or `_` is removed.
///
/// # Arguments
///
/// * `line` - A line of markdown outside of a code block
pub fn protect_literals(line: &str) -> Cow<'_, str> {
    let trimmed = line.trim();
    if !line.contains(['~', '*', '_']) || trimmed.starts_with("~~~") || is_horizontal_rule(trimmed)
    {
        return Cow::Borrowed(line);
    }

    // The parser splits a table row before it looks for markup
    if trimmed.len() > 1 && trimmed.starts_with('|') && trimmed.ends_with('|') {
        let cells: Vec<_> = line.split('|').map(protect_text).collect();
        return Cow::Owned(cells.join("|"));
    }

    let text = line.trim_start();
    let content = text
        .strip_prefix('*')
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .unwrap_or(text);
    let (marker, content) = line.split_at(line.len() - content.len());
    Cow::Owned(format!("{marker}{}", protect_text(content)))
}

/// Turns the placeholders of [`protect_literals`] back into the characters.
///
/// # Arguments
///
/// * `text` - Rendered text
pub fn restore_literals(text: &str) -> Cow<'_, str> {
    if !text.contains(PLACEHOLDERS.map(|(_, placeholder)| placeholder)) {
        return Cow::Borrowed(text);
    }
    let restore = |ch| {
        PLACEHOLDERS
            .iter()
            .find(|(_, placeholder)| *placeholder == ch)
            .map_or(ch, |(literal, _)| *literal)
    };
    Cow::Owned(text.chars().map(restore).collect())
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    trimmed.len() >= 3
        && ['*', '_']
            .iter()
            .any(|&ch| trimmed.chars().all(|c| c == ch))
}

fn protect_text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut literals = literal_markers(&chars);

    let mut end = 0;
    for group in chars.chunk_by(|a, b| a == b) {
        end += group.len();
        if group.first() == Some(&'~') && !group.len().is_multiple_of(2) {
            literals.push(end - 1);
        }
    }
    literals.sort_unstable();
    let is_literal = |position| literals.binary_search(&position).is_ok();

    let mut result = String::with_capacity(text.len() + 2 * literals.len());
    let mut is_escape = false;
    let mut next = chars.iter().skip(1);
    for (position, &ch) in chars.iter().enumerate() {
        // An odd backslash in a row escapes the character after it
        is_escape = ch == '\\' && !is_escape;
        let is_marker_next = matches!(next.next(), Some('*' | '_'));
        if is_escape && is_marker_next && is_literal(position + 1) {
            continue;
        }
        result.push(if is_literal(position) {
            placeholder(ch)
        } else {
            ch
        });
    }
    result
}

fn placeholder(literal: char) -> char {
    PLACEHOLDERS
        .iter()
        .find(|(ch, _)| *ch == literal)
        .map_or(literal, |(_, placeholder)| *placeholder)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    /// Protects a line and shows each protected character as `<character>`.
    fn fixture_protected(line: &str) -> String {
        PLACEHOLDERS
            .iter()
            .fold(protect_literals(line).into_owned(), |text, (ch, mark)| {
                text.replace(*mark, &format!("<{ch}>"))
            })
    }

    #[test]
    fn test_protects_only_tildes_without_partner() {
        let fixture = ["~/a ~5", "~~old~~", "~~~/a~~", "~~~bash", "a ~~~/b"];
        let actual = fixture.map(fixture_protected);
        let expected = ["<~>/a <~>5", "~~old~~", "~~~/a~~", "~~~bash", "a ~~<~>/b"];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_protects_markers_that_are_text() {
        let fixture = [
            "*.rs and *.toml",
            "2 * 3 * 4",
            "src/**/*.rs and src/*.ts",
            "int *p, char **q",
            "call _foo in snake_case_name",
            "*open **bold**",
            "**open *it*",
            "***a**",
            r"\*.rs \*\*a\*\* \_b_",
            "* *.rs",
            "> * a",
            "| *a | b* | *c* |",
        ];
        let actual = fixture.map(fixture_protected);
        let expected = [
            "<*>.rs and <*>.toml",
            "2 <*> 3 <*> 4",
            "src/<*><*>/<*>.rs and src/<*>.ts",
            "int <*>p, char <*><*>q",
            "call <_>foo in snake<_>case<_>name",
            "<*>open **bold**",
            "<*><*>open *it*",
            "<*>**a**",
            "<*>.rs <*><*>a<*><*> <_>b<_>",
            "* <*>.rs",
            "> <*> a",
            "| <*>a | b<*> | *c* |",
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_markup_is_not_protected() {
        let fixture = [
            "*a* _b_ **c** __d__ ***e*** **_f_**",
            "**Note:**text and (**`code`**), **「x」**y",
            "**a *b* c** *a **b** c* **a *b***",
            "`*.rs` ``a ` _b`` *c* `open *d",
            "***",
            "___",
            "  * item",
        ];
        let actual = fixture.map(fixture_protected);
        let expected = fixture.map(String::from);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_restores_protected_characters() {
        let fixture = "cp ~/a ~~old~~ *.rs _b *c*";
        let actual = restore_literals(&protect_literals(fixture)).into_owned();
        let expected = fixture;
        assert_eq!(actual, expected);
    }
}
