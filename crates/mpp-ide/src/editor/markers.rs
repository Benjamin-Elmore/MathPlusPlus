//! Taking a marker away (EDITFLOW E8c): Backspace right after `# `, `- `,
//! `1. ` or `---`, or on either side of a shown `**…**`, `*…*` or `$…$`, gives
//! the line or the words back as plain text. Each is one undo step, and only
//! the marker goes, never the text.

use std::ops::Range;

use super::mathline::{display_around, line_bounds, MathsState};
use super::rules::{heading_prefix, in_fence, list_marker};
use super::Editor;
use crate::page::Page;

/// The marker opening the line at `ls`: its range and where the text starts.
fn line_marker(text: &str, ls: usize, le: usize) -> Option<Range<usize>> {
    let line = &text[ls..le];
    if line.len() >= 3 && line.trim_end().bytes().all(|b| b == b'-') && line.trim_end().len() >= 3 {
        return Some(ls..le);
    }
    let hashes = heading_prefix(line);
    if hashes > 0 && line[..hashes].ends_with([' ', '\t']) {
        return Some(ls..ls + hashes);
    }
    let (indent, _, content) = list_marker(line)?;
    let gap = line[content..].len() - line[content..].trim_start_matches([' ', '\t']).len();
    Some(ls + indent..ls + content + gap)
}

impl Editor {
    /// Backspace just after a marker (Delete just before it, with `fwd`): the
    /// marker goes and its text stays. `page` is the page on screen: inline
    /// markers and `$$` are only taken when they are shown there. False when
    /// there is no marker there.
    pub fn delete_marker(&mut self, maths: &mut MathsState, page: &Page, fwd: bool) -> bool {
        if self.selection().is_some() {
            return false;
        }
        let caret = self.caret;
        if let Some((open, close)) = page.pair_at(caret, fwd) {
            let inner = self.text[open.end..close.start].to_string();
            let to = if caret <= open.end {
                open.start
            } else {
                open.start + inner.len() + caret.saturating_sub(close.end)
            };
            self.maths_step(open.start..close.end, &inner, Some(to));
            return true;
        }
        if !fwd && self.text[..caret].ends_with('$') {
            // Just after inline maths whose `$` is not shown: into the maths,
            // where its last character goes, not a letter before it.
            let raw = page.math_ranges.iter().find(|r| r.end + 1 == caret);
            if let Some(end) = raw.filter(|r| !r.is_empty()).map(|r| r.end) {
                self.move_caret(end, false);
                self.backspace_maths();
                return true;
            }
        }
        if let Some((open, close)) = display_around(&self.text, caret) {
            // At the start of a maths block whose `$$` shows: back to text.
            let shown = page.marks.iter().any(|m| m.span.start == open);
            let inside = close != usize::MAX && caret >= open + 2 && caret <= close;
            return !fwd
                && shown
                && inside
                && self.text[open + 2..caret].trim().is_empty()
                && self.make_prose(maths, caret);
        }
        let (ls, le) = line_bounds(&self.text, caret);
        if in_fence(&self.text, ls) {
            return false;
        }
        let Some(m) = line_marker(&self.text, ls, le) else {
            return false;
        };
        if caret != if fwd { m.start } else { m.end } {
            return false;
        }
        let doc = mpp_syntax::document::parse_document(&self.text);
        if !crate::page::markers::has_line_marker(&doc, caret) {
            return false;
        }
        // The text becomes a paragraph of its own, not part of its neighbours.
        let blank = |r: Range<usize>| self.text[r].trim().is_empty();
        let before = ls > 0 && !blank(line_bounds(&self.text, ls - 1).0..ls);
        let after = le < self.text.len() && !blank(le..line_bounds(&self.text, le + 1).1);
        let rest = &self.text[m.end..le];
        let mut new = String::new();
        if before {
            new.push('\n');
        }
        let to = ls + new.len();
        new.push_str(rest);
        if after {
            new.push('\n');
        }
        self.maths_step(ls..le, &new, Some(to));
        true
    }
}
