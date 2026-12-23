//! Removing a whole maths block (EDITFLOW E6): the × at its corner, and
//! Backspace in an empty one. The block goes with one blank line, in one undo
//! step, and the text around it stays apart as it was.

use std::ops::Range;

use super::Editor;

/// What goes when the block at `block` is removed: the range to replace, what
/// takes its place, and where the text after it starts then.
fn removal(text: &str, block: Range<usize>) -> (Range<usize>, String, usize) {
    let head = text[..block.start].trim_end();
    let tail_at = text.len() - text[block.end..].trim_start().len();
    let before = &text[head.len()..block.start];
    let after = &text[block.end..tail_at];
    let (first, last) = (head.is_empty(), tail_at == text.len());
    // Words on the block's own line: only the maths goes, and its line stays.
    let glued_before = !first && !before.contains('\n');
    let glued_after = !last && !after.contains('\n');
    if glued_before || glued_after {
        let start = block.start - (before.len() - before.trim_end_matches(' ').len());
        let end = block.end + (after.len() - after.trim_start_matches(' ').len());
        let with = if glued_before && glued_after { " " } else { "" };
        // Spaces that indent the line are not between the block and words.
        let start = if glued_before { start } else { block.start };
        return (start..end, with.to_string(), start + with.len());
    }
    let lines = |s: &str| s.matches('\n').count();
    // Its own blank line goes; text on both sides keeps one between it.
    let gap = (lines(before) + lines(after)).saturating_sub(2);
    let gap = if first || last { gap } else { gap.max(2) };
    // The next line keeps its own indent.
    let end = after.rfind('\n').map_or(block.end, |i| block.end + i + 1);
    let end = if last { tail_at } else { end };
    let start = head.len();
    (start..end, "\n".repeat(gap), start + gap)
}

impl Editor {
    /// Removes the maths block at `block` (its whole source range) and one
    /// blank line, as one undo step. A caret in the block goes to the start of
    /// what came after it; a caret anywhere else stays with its text.
    pub fn remove_block(&mut self, block: Range<usize>) -> bool {
        self.take_block(block, false)
    }

    /// Backspace in an empty maths block (only spaces between its `$$`): the
    /// block goes, as with its ×, and the caret goes to the end of the text
    /// before it. False when the caret is in no empty block.
    pub fn backspace_empty_block(&mut self) -> bool {
        if self.selection().is_some() {
            return false;
        }
        let Some((open, end)) = self.display_block() else {
            return false;
        };
        let empty = self
            .text
            .get(open + 2..end - 2)
            .is_some_and(|t| t.trim().is_empty());
        empty && self.take_block(open..end, true)
    }

    fn take_block(&mut self, block: Range<usize>, back: bool) -> bool {
        let Some(src) = self.text.get(block.clone()) else {
            return false;
        };
        // The range without blank space at its ends.
        let start = block.start + (src.len() - src.trim_start().len());
        let end = start + src.trim().len();
        if start == end {
            return false;
        }
        let here = self.caret >= start && self.caret <= end;
        let (range, with, next) = removal(&self.text, start..end);
        let to = if back { range.start } else { next };
        self.maths_step(range, &with, here.then_some(to));
        self.last_kind = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text after the block `$$ x $$` in `src` is removed; Ctrl+Z must
    /// give back `src`.
    fn without(src: &str) -> String {
        let at = src.find("$$ x $$").expect("the block");
        let mut e = Editor::new(src);
        e.move_caret(at + 3, false);
        assert!(e.remove_block(at..at + 7));
        let out = e.text().to_string();
        assert!(e.undo());
        assert_eq!(e.text(), src, "one undo step");
        assert_eq!(e.caret(), at + 3);
        out
    }

    #[test]
    fn a_block_goes_with_one_blank_line() {
        for (src, want) in [
            ("$$ x $$", ""),
            ("$$ x $$\n\n", ""),
            ("$$ x $$\n\nB", "B"),
            ("A\n\n$$ x $$", "A"),
            ("A\n\n$$ x $$\n", "A\n"),
            ("A\n\n$$ x $$\n\nB", "A\n\nB"),
            ("A\n\n\n$$ x $$\n\n\nB", "A\n\n\n\nB"),
            ("A\n$$ x $$\nB", "A\n\nB"),
            ("A\n\n$$ x $$\n\n  B", "A\n\n  B"),
            ("$$ a $$\n\n$$ x $$\n\n$$ b $$", "$$ a $$\n\n$$ b $$"),
            ("say $$ x $$ now", "say now"),
            ("say $$ x $$\n\nB", "say\n\nB"),
            ("A\n\n$$ x $$ now", "A\n\nnow"),
        ] {
            assert_eq!(without(src), want, "from {src:?}");
        }
    }

    #[test]
    fn the_caret_stays_with_its_text() {
        let src = "One.\n\n$$ x $$\n\nTwo.";
        let mut e = Editor::new(src);
        e.move_caret(src.len() - 2, false);
        assert!(e.remove_block(6..13));
        assert_eq!(&e.text()[e.caret()..], "o.");
        let mut e = Editor::new(src);
        e.move_caret(2, false);
        assert!(e.remove_block(6..13));
        assert_eq!(e.caret(), 2);
    }

    #[test]
    fn backspace_removes_only_an_empty_block() {
        let mut e = Editor::new("A\n\n$$  $$\n\nB");
        e.move_caret(6, false);
        assert!(e.backspace_empty_block());
        assert_eq!((e.text(), e.caret()), ("A\n\nB", 1));
        let mut e = Editor::new("$$ x $$");
        e.move_caret(3, false);
        assert!(!e.backspace_empty_block());
        // An unclosed block is still being typed.
        let mut e = Editor::new("$$ ");
        e.move_caret(3, false);
        assert!(!e.backspace_empty_block());
    }
}
