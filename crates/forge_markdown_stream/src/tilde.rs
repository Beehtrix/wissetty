//! Protection of single tildes from the inline parser.
//!
//! The tokenizer of `streamdown-parser` knows only the pair `~~` and drops a
//! single `~`, which would turn `~/file` into `/file`.

use std::borrow::Cow;

/// Stands for a protected `~`. Unicode reserves this code point for internal
/// use, so it does not occur in text, and it is as wide as a `~`.
const PLACEHOLDER: char = '\u{FDD0}';

/// Replaces each `~` that has no partner in its run with a placeholder.
///
/// Code fences of tildes stay as they are.
///
/// # Arguments
///
/// * `line` - A line of markdown outside of a code block
pub fn protect_tildes(line: &str) -> Cow<'_, str> {
    if !line.contains('~') || line.trim_start().starts_with("~~~") {
        return Cow::Borrowed(line);
    }

    let mut result = String::with_capacity(line.len() + 2);
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '~' {
            result.push(ch);
        } else if chars.next_if_eq(&'~').is_some() {
            result.push_str("~~");
        } else {
            result.push(PLACEHOLDER);
        }
    }
    Cow::Owned(result)
}

/// Turns the placeholders of [`protect_tildes`] back into `~`.
///
/// # Arguments
///
/// * `text` - Rendered text
pub fn restore_tildes(text: &str) -> Cow<'_, str> {
    if text.contains(PLACEHOLDER) {
        Cow::Owned(text.replace(PLACEHOLDER, "~"))
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_protects_only_tildes_without_partner() {
        let fixture = ["~/a ~5", "~~old~~", "~~~/a~~", "~~~bash", "plain"];
        let actual = fixture.map(|line| protect_tildes(line).into_owned());
        let expected = [
            "\u{FDD0}/a \u{FDD0}5",
            "~~old~~",
            "~~~/a~~",
            "~~~bash",
            "plain",
        ]
        .map(String::from);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_restores_protected_tildes() {
        let fixture = "cp ~/a ~~old~~ ~/b";
        let actual = restore_tildes(&protect_tildes(fixture)).into_owned();
        let expected = fixture;
        assert_eq!(actual, expected);
    }
}
