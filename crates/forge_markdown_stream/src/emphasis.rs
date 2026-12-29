//! Finds the `*` and `_` of a line that are not emphasis.
//!
//! The parser turns a style on or off at every marker and never shows it, so
//! `*.rs` would become `.rs`. This module pairs the markers by the rules of
//! CommonMark, with two differences:
//!
//! - `**` also works next to punctuation, as in `**Note:**text`, because models
//!   often write it that way.
//! - A marker after a slash does not close, because `src/*.rs` is a path.

use std::ops::Range;

/// A run of the same marker.
struct Run {
    marker: char,
    start: usize,
    len: usize,
    can_open: bool,
    can_close: bool,
    /// Markers at the end of the run that open emphasis
    opening: usize,
    /// Markers at the start of the run that close emphasis
    closing: usize,
}

impl Run {
    fn new(marker: char, chars: &[char], range: Range<usize>) -> Self {
        let len = range.len();
        let neighbor = |position: Option<usize>| position.and_then(|i| chars.get(i)).copied();
        let before = neighbor(range.start.checked_sub(1)).unwrap_or(' ');
        let after = neighbor(Some(range.end)).unwrap_or(' ');

        let is_punctuation = |ch: char| !ch.is_alphanumeric() && !ch.is_whitespace();
        let is_lenient = marker == '*' && len >= 2;
        let is_left = !after.is_whitespace()
            && (is_lenient || !is_punctuation(after) || !before.is_alphanumeric());
        let is_right = !before.is_whitespace()
            && (is_lenient || !is_punctuation(before) || !after.is_alphanumeric());

        // An underscore inside a word is a part of the name
        let is_star = marker == '*';
        Self {
            marker,
            start: range.start,
            len,
            can_open: is_left && (is_star || !is_right || is_punctuation(before)),
            can_close: is_right && before != '/' && (is_star || !is_left || is_punctuation(after)),
            opening: 0,
            closing: 0,
        }
    }

    fn unused(&self) -> usize {
        self.len - self.opening - self.closing
    }

    fn is_closed_by(&self, closer: &Run) -> bool {
        // CommonMark: `**` and `*` do not match when one of them could do both
        let is_ambiguous =
            (self.can_open && self.can_close) || (closer.can_open && closer.can_close);
        let is_mismatch = is_ambiguous
            && (self.len + closer.len).is_multiple_of(3)
            && !self.len.is_multiple_of(3);

        self.marker == closer.marker && self.can_open && self.unused() > 0 && !is_mismatch
    }
}

/// Returns the positions of the `*` and `_` that are text.
///
/// # Arguments
///
/// * `chars` - Text without a list marker, as in one paragraph line or one cell
///   of a table
pub fn literal_markers(chars: &[char]) -> Vec<usize> {
    let mut runs: Vec<Run> = Vec::new();

    for mut closer in find_runs(chars) {
        while closer.can_close && closer.unused() > 0 {
            let Some((position, opener)) = runs
                .iter_mut()
                .enumerate()
                .rfind(|(_, opener)| opener.is_closed_by(&closer))
            else {
                break;
            };
            let used = opener.unused().min(closer.unused()).min(2);
            opener.opening += used;
            closer.closing += used;
            // Emphasis does not overlap
            for run in runs.iter_mut().skip(position + 1) {
                run.can_open = false;
            }
        }
        runs.push(closer);
    }

    runs.iter()
        .flat_map(|run| run.start + run.closing..run.start + run.len - run.opening)
        .collect()
}

/// Finds the runs of `*` and `_` outside of inline code.
fn find_runs(chars: &[char]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut code_ticks = None;
    let mut start = 0;

    for group in chars.chunk_by(|a, b| a == b) {
        let end = start + group.len();
        match (group.first().copied(), code_ticks) {
            (Some('`'), None) => code_ticks = Some(group.len()),
            (Some('`'), Some(ticks)) if ticks == group.len() => code_ticks = None,
            (Some(marker @ ('*' | '_')), None) => {
                if is_escaped(chars, start) {
                    // The first marker is text, the rest is a run of its own
                    let mut run = Run::new(marker, chars, start..start + 1);
                    (run.can_open, run.can_close) = (false, false);
                    runs.push(run);
                    start += 1;
                }
                if start < end {
                    runs.push(Run::new(marker, chars, start..end));
                }
            }
            _ => {}
        }
        start = end;
    }
    runs
}

/// Whether an odd number of backslashes stands before the position.
fn is_escaped(chars: &[char], position: usize) -> bool {
    let backslashes = chars
        .iter()
        .take(position)
        .rev()
        .take_while(|&&ch| ch == '\\')
        .count();
    !backslashes.is_multiple_of(2)
}
