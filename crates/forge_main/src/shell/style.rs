//! Markup of the status text for the prompt of each shell.
//!
//! A shell has to know which parts of its prompt take no space on the screen,
//! and every shell has its own way to say it.

use std::fmt::{self, Display};

/// Color of the 256-color palette.
#[derive(Debug, Clone, Copy)]
pub struct PromptColor(u8);

impl PromptColor {
    /// White (color 15)
    pub const WHITE: Self = Self(15);
    /// Cyan (color 134)
    pub const CYAN: Self = Self(134);
    /// Green (color 2)
    pub const GREEN: Self = Self(2);
    /// Yellow (color 3)
    pub const YELLOW: Self = Self(3);
    /// Dimmed gray (color 240)
    pub const DIMMED: Self = Self(240);
}

/// How a shell marks colors in its prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptStyle {
    /// ZSH prompt escapes such as `%F{2}`, which ZSH itself interprets.
    #[cfg(not(windows))]
    Zsh,
    /// ANSI colors between the bytes that Readline uses to mark text without
    /// width.
    #[cfg(not(windows))]
    Bash,
    /// Plain ANSI colors. PSReadLine finds the width itself.
    #[cfg(any(windows, feature = "powershell"))]
    PowerShell,
}

impl PromptStyle {
    /// Prepares a text without color.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to show
    pub fn text(self, text: impl Into<String>) -> StyledText {
        StyledText { style: self, text: text.into(), color: None, bold: false }
    }
}

/// A text with the markup of one shell.
#[derive(Debug, Clone)]
pub struct StyledText {
    style: PromptStyle,
    text: String,
    color: Option<PromptColor>,
    bold: bool,
}

impl StyledText {
    /// Sets the text color.
    pub fn fg(mut self, color: PromptColor) -> Self {
        self.color = Some(color);
        self
    }

    /// Makes the text bold.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    #[cfg(not(windows))]
    fn fmt_zsh(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.bold {
            write!(f, "%B")?;
        }
        if let Some(PromptColor(color)) = self.color {
            write!(f, "%F{{{color}}}")?;
        }

        // ZSH reads a single `%` as the start of an escape
        write!(f, "{}", self.text.replace('%', "%%"))?;

        // Closing escapes in reverse order
        if self.color.is_some() {
            write!(f, "%f")?;
        }
        if self.bold {
            write!(f, "%b")?;
        }
        Ok(())
    }

    /// Writes ANSI colors, each between the two given marks.
    fn fmt_ansi(&self, f: &mut fmt::Formatter<'_>, start: &str, end: &str) -> fmt::Result {
        // A control character in a name could end the marked part or move the
        // cursor
        let text: String = self.text.chars().filter(|c| !c.is_control()).collect();

        let mut codes = Vec::new();
        if self.bold {
            codes.push("1".to_string());
        }
        if let Some(PromptColor(color)) = self.color {
            codes.push(format!("38;5;{color}"));
        }
        if codes.is_empty() {
            return write!(f, "{text}");
        }
        write!(
            f,
            "{start}\x1b[{}m{end}{text}{start}\x1b[0m{end}",
            codes.join(";")
        )
    }
}

impl Display for StyledText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.style {
            #[cfg(not(windows))]
            PromptStyle::Zsh => self.fmt_zsh(f),
            #[cfg(not(windows))]
            PromptStyle::Bash => self.fmt_ansi(f, "\x01", "\x02"),
            #[cfg(any(windows, feature = "powershell"))]
            PromptStyle::PowerShell => self.fmt_ansi(f, "", ""),
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn test_zsh_plain_text() {
        let actual = PromptStyle::Zsh.text("hello").to_string();
        let expected = "hello";
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_zsh_bold() {
        let actual = PromptStyle::Zsh.text("hello").bold().to_string();
        let expected = "%Bhello%b";
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_zsh_bold_and_color() {
        let fixture = PromptStyle::Zsh.text("hello").bold().fg(PromptColor::WHITE);
        let actual = fixture.to_string();
        let expected = "%B%F{15}hello%f%b";
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_zsh_color() {
        let fixture = PromptStyle::Zsh.text("hello").fg(PromptColor::DIMMED);
        let actual = fixture.to_string();
        let expected = "%F{240}hello%f";
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_zsh_escapes_percent_in_text() {
        let fixture = PromptStyle::Zsh
            .text("my%Bmodel-50%")
            .fg(PromptColor::DIMMED);
        let actual = fixture.to_string();
        let expected = "%F{240}my%%Bmodel-50%%%f";
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_bash_styles() {
        let fixture = [
            PromptStyle::Bash.text("hello"),
            PromptStyle::Bash.text("hello").bold(),
            PromptStyle::Bash.text("hello").fg(PromptColor::DIMMED),
            PromptStyle::Bash
                .text("hello")
                .bold()
                .fg(PromptColor::WHITE),
        ];
        let actual = fixture.map(|text| text.to_string());
        let expected = [
            "hello",
            "\x01\x1b[1m\x02hello\x01\x1b[0m\x02",
            "\x01\x1b[38;5;240m\x02hello\x01\x1b[0m\x02",
            "\x01\x1b[1;38;5;15m\x02hello\x01\x1b[0m\x02",
        ]
        .map(String::from);
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_bash_drops_control_characters_only() {
        let actual = PromptStyle::Bash
            .text("a\x1b[2J\x02b\nc\u{9b}d $(id) `id` \\w")
            .to_string();
        let expected = "a[2Jbcd $(id) `id` \\w";
        assert_eq!(actual, expected);
    }

    #[cfg(any(windows, feature = "powershell"))]
    #[test]
    fn test_powershell_styles() {
        let fixture = [
            PromptStyle::PowerShell.text("a\x1b[2J"),
            PromptStyle::PowerShell
                .text("hello")
                .bold()
                .fg(PromptColor::WHITE),
        ];
        let actual = fixture.map(|text| text.to_string());
        let expected = ["a[2J", "\x1b[1;38;5;15mhello\x1b[0m"].map(String::from);
        assert_eq!(actual, expected);
    }
}
