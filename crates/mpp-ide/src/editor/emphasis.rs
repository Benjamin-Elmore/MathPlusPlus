//! Bold and italic from a button: puts the format's own markers (`**`, `*`)
//! around the selection, or an empty pair around the caret, and takes them off
//! again. What the grammar cannot read is never written: a marker touching a
//! space, and bold and italic that start or end at the same place.

use std::ops::Range;

use mpp_syntax::Span;

use super::mathline::line_bounds;
use super::rules::{heading_prefix, in_fence, list_marker};
use super::Editor;

/// Bold or italic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    Bold,
    Italic,
}

impl Emphasis {
    /// What the file holds on each side of the words.
    pub fn marker(self) -> &'static str {
        match self {
            Emphasis::Bold => "**",
            Emphasis::Italic => "*",
        }
    }
}

/// What a click does: the text to replace, what goes there, and what is
/// selected afterwards (an empty range puts the caret there).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Edit {
    range: Range<usize>,
    with: String,
    select: Range<usize>,
}

/// The runs of `*` in `s` as (start, length), skipping maths, code and escapes.
fn runs(s: &str) -> Vec<(usize, usize)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut k = 0;
    while k < b.len() {
        match b[k] {
            b'\\' => k += 2,
            c @ (b'$' | b'`') => {
                let close = b[k + 1..].iter().position(|&x| x == c);
                k += close.map_or(1, |n| n + 2);
            }
            b'*' => {
                let n = b[k..].iter().take_while(|&&x| x == b'*').count();
                out.push((k, n));
                k += n;
            }
            _ => k += 1,
        }
    }
    out
}

/// How many `*` end `s`.
fn stars_before(s: &str) -> usize {
    s.len() - s.trim_end_matches('*').len()
}

/// How many `*` start `s`.
fn stars_after(s: &str) -> usize {
    s.len() - s.trim_start_matches('*').len()
}

/// The edit at a caret with nothing selected.
fn at_caret(text: &str, content: usize, line_end: usize, c: usize, m: &str) -> Option<Edit> {
    let (before, after) = (&text[content..c], &text[c..line_end]);
    let (nb, na) = (stars_before(before), stars_after(after));
    if nb == 0 && na == 0 {
        return Some(Edit {
            range: c..c,
            with: format!("{m}{m}"),
            select: c + m.len()..c + m.len(),
        });
    }
    if nb == m.len() && na == m.len() {
        // The empty pair a click before this one wrote.
        return Some(Edit {
            range: c - nb..c + na,
            with: String::new(),
            select: c - nb..c - nb,
        });
    }
    // At the end of the bold words: out of them.
    let open = runs(before).iter().filter(|r| r.1 == m.len()).count() % 2 == 1;
    (nb == 0 && na == m.len() && open).then(|| Edit {
        range: c..c,
        with: String::new(),
        select: c + na..c + na,
    })
}

/// The edit for the selection `sel` on one line.
fn on_selection(
    text: &str,
    content: usize,
    line_end: usize,
    sel: Range<usize>,
    m: &str,
) -> Option<Edit> {
    let n = m.len();
    let (mut r, mut s) = (sel.clone(), text.get(sel)?);
    // Markers picked up at both ends of the selection belong to the words.
    let own = stars_before(s);
    if own > 0 && own < 3 && own == stars_after(s) && s.len() > 2 * own {
        r = r.start + own..r.end - own;
        s = &text[r.clone()];
    }
    let (nb, na) = (
        stars_before(&text[content..r.start]),
        stars_after(&text[r.end..line_end]),
    );
    if nb == na && (nb == 1 || nb == 2) {
        // The words have these markers already: off again. They have the other
        // ones: changed, since the format cannot hold both on the same words.
        let with = if nb == n {
            s.to_string()
        } else {
            format!("{m}{s}{m}")
        };
        let start = r.start - nb;
        let from = start + if nb == n { 0 } else { n };
        return Some(Edit {
            range: start..r.end + na,
            with,
            select: from..from + s.len(),
        });
    }
    if nb > 0 || na > 0 || s.starts_with('*') || s.ends_with('*') {
        return None;
    }
    // Inside words that are bold already, or across one end of them.
    let count = |t: &str, want: usize| runs(t).iter().filter(|x| x.1 == want).count();
    if count(&text[content..r.start], n) % 2 == 1 || count(s, 1) % 2 == 1 || count(s, 2) % 2 == 1 {
        return None;
    }
    // Bold words inside the selection: the whole selection is bold instead.
    let mut inner = s.to_string();
    for (at, len) in runs(s).into_iter().rev() {
        if len == n {
            inner.replace_range(at..at + len, "");
        }
    }
    Some(Edit {
        with: format!("{m}{inner}{m}"),
        select: r.start + n..r.start + n + inner.len(),
        range: r,
    })
}

impl Editor {
    fn emphasis_edit(&self, kind: Emphasis) -> Option<Edit> {
        let text = &self.text;
        let sel = self.selection().unwrap_or(self.caret..self.caret);
        // Spaces and line ends at the edges of the selection are left out.
        let raw = text.get(sel.clone())?;
        let lead = raw.len() - raw.trim_start().len();
        let mut r = if raw.trim().is_empty() {
            self.caret..self.caret
        } else {
            sel.start + lead..sel.start + raw.trim_end().len()
        };
        let (ls, le) = line_bounds(text, r.start);
        if r.end > le || in_fence(text, ls) {
            return None;
        }
        // Never around a heading's or a list item's own marker.
        let line = &text[ls..le];
        let mark = list_marker(line).map_or_else(|| heading_prefix(line), |(_, _, c)| c);
        let content = (ls + mark).min(le);
        if r.is_empty() {
            // Before the line's own marker: at the start of its words.
            let c = r.start.max(content);
            return at_caret(text, content, le, c, kind.marker());
        }
        if r.start < content {
            let gap = text.get(content..r.end)?;
            r.start = r.end - gap.trim_start().len();
        }
        let dollars = text[r.clone()].matches('$').count();
        if r.is_empty() || dollars % 2 == 1 {
            return None;
        }
        on_selection(text, content, le, r, kind.marker())
    }

    /// True when [`Editor::emphasise`] has something to do here (in prose; the
    /// page knows whether the caret is in maths).
    pub fn can_emphasise(&self, kind: Emphasis) -> bool {
        self.emphasis_edit(kind).is_some()
    }

    /// Makes the selection bold or italic, or takes that off again; with
    /// nothing selected, an empty pair of markers with the caret in it. One
    /// undo step. False when there is nothing it can do here.
    pub fn emphasise(&mut self, kind: Emphasis) -> bool {
        let Some(e) = self.emphasis_edit(kind) else {
            return false;
        };
        if self.text[e.range.clone()] != e.with {
            self.replace_node(Span::new(e.range.start, e.range.end), &e.with);
        }
        if e.select.is_empty() {
            self.move_caret(e.select.start, false);
        } else {
            self.select(e.select);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpp_syntax::document::parse_document;

    /// `‹` and `›` mark the selection, `|` the caret.
    fn run(marked: &str, kind: Emphasis) -> Option<String> {
        let mut e = match (marked.find('‹'), marked.find('›')) {
            (Some(a), Some(b)) => {
                let mut e = Editor::new(marked.replace(['‹', '›'], ""));
                e.select(a..b - '‹'.len_utf8());
                e
            }
            _ => {
                let mut e = Editor::new(marked.replace('|', ""));
                e.move_caret(marked.find('|').expect("a caret"), false);
                e
            }
        };
        let was = e.text().to_string();
        if !e.emphasise(kind) {
            assert_eq!(e.text(), was);
            return None;
        }
        let mut out = e.text().to_string();
        match e.selection() {
            Some(s) => {
                out.insert(s.end, '›');
                out.insert(s.start, '‹');
            }
            None => out.insert(e.caret(), '|'),
        }
        Some(out)
    }

    #[test]
    fn a_selection_is_wrapped_and_unwrapped() {
        use Emphasis::*;
        for (from, kind, to) in [
            ("a ‹word› b", Bold, "a **‹word›** b"),
            ("a **‹word›** b", Bold, "a ‹word› b"),
            ("a ‹**word**› b", Bold, "a ‹word› b"),
            ("a ‹word› b", Italic, "a *‹word›* b"),
            ("a *‹word›* b", Italic, "a ‹word› b"),
            // Never both on the same words: the format cannot hold it.
            ("a *‹word›* b", Bold, "a **‹word›** b"),
            ("a **‹word›** b", Italic, "a *‹word›* b"),
            // Spaces stay outside, a heading's or a list's marker too.
            ("a‹ word › b", Bold, "a **‹word›**  b"),
            ("‹# Title›", Bold, "# **‹Title›**"),
            ("‹- item›", Italic, "- *‹item›*"),
            ("‹* item›", Italic, "* *‹item›*"),
            // Bold words inside the selection.
            ("‹a **b** c›", Bold, "**‹a b c›**"),
            ("‹a *b* c›", Bold, "**‹a *b* c›**"),
            ("‹so $a*b$ is›", Bold, "**‹so $a*b$ is›**"),
        ] {
            let got = run(from, kind);
            assert_eq!(got.as_deref(), Some(to), "{from} {kind:?}");
            let plain = to.replace(['‹', '›'], "");
            let dump = format!("{:?}", parse_document(&plain));
            if plain.contains("**") {
                assert!(dump.contains("Strong("), "{plain}: {dump}");
            }
            if plain
                .replace("**", "")
                .trim_start_matches("* ")
                .contains('*')
                && !plain.contains('$')
            {
                assert!(dump.contains("Emphasis("), "{plain}: {dump}");
            }
        }
    }

    #[test]
    fn what_the_format_cannot_hold_is_refused() {
        use Emphasis::*;
        for (from, kind) in [
            ("**a ‹b›**", Italic),
            ("**a ‹b› c**", Bold),
            ("‹a **b› c**", Bold),
            ("‹a\n\nb›", Bold),
            ("‹a $x› + 1$", Bold),
            ("```\n‹a›\n```", Bold),
            ("*a|*", Bold),
        ] {
            assert_eq!(run(from, kind), None, "{from} {kind:?}");
        }
    }

    #[test]
    fn with_no_selection_a_pair_opens_closes_and_is_left() {
        use Emphasis::*;
        for (from, kind, to) in [
            ("a | b", Bold, "a **|** b"),
            ("a **|** b", Bold, "a | b"),
            ("a **word|** b", Bold, "a **word**| b"),
            ("|", Italic, "*|*"),
            ("|# Title", Bold, "# **|**Title"),
            ("|- item", Italic, "- *|*item"),
            ("*|*", Italic, "|"),
        ] {
            assert_eq!(run(from, kind).as_deref(), Some(to), "{from} {kind:?}");
        }
    }
}
