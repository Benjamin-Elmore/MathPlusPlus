//! Maths lines. Every line is either prose or maths, and a maths line is saved
//! as a `$$ … $$` block, so the file format does not change.
//!
//! Ways in: Ctrl+M (or a click on the ∑ marker) flips the caret's line between
//! prose and maths; Alt+= and Insert → Maths line make it maths; typing `$`,
//! `=` or `:=` on an empty line starts a maths line; and a finished prose line
//! that reads as maths (`x := 5`, `E = 2x + 5`, `1.32 + 5 =`) becomes one by
//! itself. Every change is an undo step of its own, so the first Ctrl+Z gives
//! back exactly what was typed.

use std::ops::Range;

use super::{EditKind, Editor};
use crate::hints::Hint;

/// An empty maths line, with the caret going between the two spaces.
const EMPTY_LINE: &str = "$$  $$";

/// What the view remembers about maths lines for one open file.
#[derive(Debug, Clone, Default)]
pub struct MathsState {
    /// Auto-detect is switched off (it is on by default).
    pub auto_off: bool,
    /// Lines auto-detect has already turned into maths, or that were turned
    /// back into prose, with where each started: never turned into maths again
    /// by themselves. The same text typed again on another line (`R =` asked a
    /// second time further down, E-F3) is a new line and is turned.
    pub kept: Vec<(String, usize)>,
}

impl MathsState {
    /// True when the line `line` starting at `ls` was already turned (or kept
    /// as prose) once.
    pub fn is_kept(&self, line: &str, ls: usize) -> bool {
        self.kept.iter().any(|(k, at)| k == line && *at == ls)
    }

    /// Remembers the line `line` starting at `ls` (see [`MathsState::kept`]).
    pub fn keep(&mut self, line: String, ls: usize) {
        if !self.is_kept(&line, ls) {
            self.kept.push((line, ls));
        }
    }
}

/// Where the caret was before a frame's input: auto-detect looks at that line
/// once the caret has left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineMark {
    pub line_start: usize,
    pub revision: u64,
}

/// What kind of line holds an offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// A line with nothing on it.
    Empty,
    /// A maths block: the range from its opening `$$` to the end of its closing one.
    Maths(usize, usize),
    /// A plain prose line.
    Prose,
    /// A heading, list item, table row, fence, title field…: never flipped.
    Other,
}

/// `(start, end)` of the line holding `at`.
pub fn line_bounds(text: &str, at: usize) -> (usize, usize) {
    let at = at.min(text.len());
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    (start, end)
}

/// Offsets of every `$$` in the text, skipping escaped dollars.
fn display_marks(text: &str) -> Vec<usize> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut k = 0;
    while k < b.len() {
        match b[k] {
            b'\\' => k += 2,
            b'$' if b.get(k + 1) == Some(&b'$') => {
                out.push(k);
                k += 2;
            }
            _ => k += 1,
        }
    }
    out
}

/// The `$$ … $$` block around `at` (the caret anywhere from its opening `$$`
/// to just after its closing one): the offsets of the two `$$`.
pub fn display_around(text: &str, at: usize) -> Option<(usize, usize)> {
    let marks = display_marks(text);
    marks
        .chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| (p[0], p[1]))
        .find(|&(o, c)| o <= at && at <= c + 2)
        .or_else(|| {
            // An open block still being typed: from its `$$` to the end of the line.
            let &last = marks.last()?;
            (marks.len() % 2 == 1 && last <= at).then_some((last, usize::MAX))
        })
}

/// True when `at` is inside a fenced code block.
fn in_fence(text: &str, at: usize) -> bool {
    text[..at]
        .lines()
        .filter(|l| l.trim_start().starts_with("```"))
        .count()
        % 2
        == 1
}

/// True when the line is plain prose a maths line can be made from: not a
/// heading, list item, table row, quote, fence, comment, figure, import or
/// title field.
fn plain_line(line: &str) -> bool {
    let t = line.trim_start();
    let b = t.as_bytes();
    if t.is_empty() {
        return false;
    }
    if matches!(b[0], b'#' | b'|' | b'>' | b'%' | b'!' | b'`') {
        return false;
    }
    if (t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ")) || t.starts_with("[[") {
        return false;
    }
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && b.get(digits) == Some(&b'.') && b.get(digits + 1) == Some(&b' ') {
        return false;
    }
    // `Title:`, `Author:`, `Figure:`, `Using …` and other keyword lines.
    let first = t.split([' ', ':']).next().unwrap_or("");
    !matches!(
        first,
        "Title" | "Author" | "Authors" | "Date" | "Abstract" | "Figure" | "Using" | "Let"
    )
}

/// The kind of line at `at`.
pub fn line_kind(text: &str, at: usize) -> LineKind {
    let at = at.min(text.len());
    if let Some((o, c)) = display_around(text, at) {
        let end = if c == usize::MAX {
            line_bounds(text, at).1
        } else {
            c + 2
        };
        return LineKind::Maths(o, end);
    }
    let (ls, le) = line_bounds(text, at);
    let line = &text[ls..le];
    if line.trim().is_empty() {
        return LineKind::Empty;
    }
    if in_fence(text, ls) || !plain_line(line) {
        return LineKind::Other;
    }
    LineKind::Prose
}

/// Names of functions that keep a line maths (`sin(x)^2`).
const FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "sec", "csc", "cot", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "log", "ln", "lg", "exp", "sqrt", "abs", "max", "min", "sum", "prod", "int", "lim", "det",
    "gcd", "lcm", "floor", "ceil", "mod", "pi", "inf", "diff", "solve", "frac", "cdot", "times",
    "alpha", "beta", "gamma", "delta", "theta", "lambda", "mu", "sigma", "omega", "phi", "rho",
    "tau", "epsilon", "round", "approx", "about",
];

/// Names defined in the text (`speed := 5`, `f(x) := …`, `g \equiv 9.81`).
pub fn defined_names(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for mark in [":=", "\\equiv", "≡"] {
        let mut from = 0;
        while let Some(i) = text[from..].find(mark) {
            let at = from + i;
            from = at + mark.len();
            let mut head = text[..at].trim_end();
            // `f(x) :=`: the name before the brackets.
            if head.ends_with(')') {
                if let Some(open) = head.rfind('(') {
                    head = head[..open].trim_end();
                }
            }
            let name: String = head
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if name.chars().count() > 1 && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// True when a finished prose line reads as maths: it has `:=` or `≡`, or ends
/// with `=` or `= ?`, or it is symbols, digits and operators whose words are all
/// functions or defined names. A line with two or more ordinary words stays prose.
pub fn reads_as_maths(line: &str, known: &[String]) -> bool {
    // `R == 35.3  # a check`: a coder's comment is not part of the maths.
    let t = match line.find(" #") {
        Some(i) if !line.trim_start().starts_with('#') => &line[..i],
        _ => line,
    };
    let t = t.trim();
    if t.is_empty() || t.contains('$') || t.contains('`') || t.contains("[[") {
        return false;
    }
    // Each word, whether it follows a `\`, and the last other character before it.
    let mut words: Vec<(String, bool, char)> = Vec::new();
    let mut word = String::new();
    let mut prev = ' ';
    let mut before = ' ';
    for c in t.chars() {
        if c.is_alphabetic() {
            if word.is_empty() {
                words.push((String::new(), prev == '\\', before));
            }
            word.push(c);
        } else if !word.is_empty() {
            if let Some(last) = words.last_mut() {
                last.0 = std::mem::take(&mut word);
            }
        }
        if !c.is_whitespace() {
            before = c;
        }
        prev = c;
    }
    if let Some(last) = words.last_mut().filter(|_| !word.is_empty()) {
        last.0 = word;
    }
    let unit = |w: &str| mpp_syntax::units::is_unit_name(w);
    let mut ordinary = 0;
    for (i, (w, command, before)) in words.iter().enumerate() {
        let after_word = |k: usize| i >= k && matches!(words[i - k].0.as_str(), "in" | "to");
        // Units after a number, in a unit (`km/h`) or after `in`/`to` (E11):
        // `R = 3530 cm`, `v in km/h =`.
        let is_unit = unit(w)
            && (before.is_ascii_digit() || matches!(before, '/' | '·' | '*') || after_word(1));
        // `in` or `to` before a unit converts.
        let converts = matches!(w.as_str(), "in" | "to")
            && i > 0
            && words.get(i + 1).is_some_and(|(n, ..)| unit(n));
        if w.chars().count() >= 2
            && !command
            && !is_unit
            && !converts
            && !FUNCTIONS.contains(&w.as_str())
            && !known.iter().any(|k| k == w)
        {
            ordinary += 1;
        }
    }
    if ordinary >= 2 {
        return false;
    }
    let squeezed: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let strong = t.contains(":=")
        || t.contains('≡')
        || t.contains("\\equiv")
        || squeezed.ends_with('=')
        || squeezed.ends_with("=?")
        || squeezed.ends_with("≈?");
    if strong {
        return t.chars().any(|c| c.is_alphanumeric());
    }
    if ordinary > 0 {
        return false;
    }
    let op = t.chars().any(|c| "+-*/^=<>()≤≥≠·×÷−±√∫∑≈~".contains(c))
        || t.contains('\\')
        || t.split_whitespace().any(|w| w == "approx" || w == "about");
    op && t.chars().any(|c| c.is_alphanumeric())
}

/// The maths at the end of a prose sentence that ends with `=` (or `= ?`):
/// in `half of v is v/2 =`, the range of `v/2 =`. Words that are not maths
/// (`is`, `of`) end it. None when there is none, or when the whole line is
/// maths (auto-detect turns that into a maths line).
pub fn sentence_tail(line: &str) -> Option<Range<usize>> {
    let t = line.trim_end();
    let squeezed: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    if !(squeezed.ends_with('=') || squeezed.ends_with("=?")) || t.contains(['$', '\\']) {
        return None;
    }
    let maths_word = |w: &str| {
        if w.ends_with(['.', ',', ';', ':', '!']) && w != "=" {
            return false;
        }
        let mut run = String::new();
        let mut ok = true;
        for c in w.chars().chain([' ']) {
            if c.is_alphabetic() {
                run.push(c);
            } else {
                if run.chars().count() >= 2 && !FUNCTIONS.contains(&run.as_str()) {
                    ok = false;
                }
                run.clear();
            }
        }
        ok && w
            .chars()
            .all(|c| c.is_alphanumeric() || "+-*/^=?()<>.·×÷−√_'".contains(c))
    };
    // The words with their starts, from the end.
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut start = None;
    for (i, c) in t.char_indices().chain([(t.len(), ' ')]) {
        match (c.is_whitespace(), start) {
            (true, Some(s)) => {
                words.push((s, &t[s..i]));
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
    }
    let mut from = None;
    let mut maths = false;
    for &(s, w) in words.iter().rev() {
        if !maths_word(w) {
            break;
        }
        maths |= w.chars().any(|c| c.is_alphanumeric());
        from = Some(s);
    }
    let from = from.filter(|_| maths)?;
    let lead = line.len() - line.trim_start().len();
    (from > lead).then_some(from..t.len())
}

/// The maths line made from a prose line: `$` signs dropped, spaces trimmed.
/// Returns the new text and a map from each kept byte of the old line to its
/// place in the new one.
fn wrap(line: &str) -> (String, Vec<(usize, usize)>) {
    let lead = line.len() - line.trim_start().len();
    let body = line.trim();
    let mut content = String::new();
    let mut map = Vec::new();
    let mut esc = false;
    for (i, c) in body.char_indices() {
        if c == '$' && !esc {
            continue;
        }
        esc = c == '\\' && !esc;
        map.push((lead + i, 3 + content.len()));
        content.push(c);
    }
    map.push((lead + body.len(), 3 + content.len()));
    (format!("$$ {content} $$"), map)
}

impl Editor {
    /// Replaces `range` with `with` as an undo step of its own; the caret goes to
    /// `caret` when given, or keeps its place relative to the text around it.
    pub(super) fn maths_step(&mut self, range: Range<usize>, with: &str, caret: Option<usize>) {
        self.record(EditKind::Other, false);
        self.splice(range, with);
        if let Some(c) = caret {
            self.caret = c.min(self.text.len());
        }
        self.anchor = None;
        self.fixup();
        self.revision += 1;
    }

    /// Makes the line at `at` a maths line. False when it already is one or is
    /// not a line maths can be made from (a heading, a list item…).
    pub fn make_maths(&mut self, at: usize) -> bool {
        let (ls, le) = line_bounds(&self.text, at);
        match line_kind(&self.text, at) {
            LineKind::Empty => {
                let caret = (self.caret >= ls && self.caret <= le).then_some(ls + 3);
                self.maths_step(ls..le, EMPTY_LINE, caret);
                if caret.is_none() {
                    self.caret = self.caret.min(self.text.len());
                }
                true
            }
            LineKind::Prose => {
                let line = self.text[ls..le].to_string();
                let (mut new, map) = wrap(&line);
                let mut base = ls;
                // A maths line stands alone: blank lines part it from the
                // paragraph lines around it.
                let before = ls > 0 && !line_blank_before(&self.text, ls);
                let after = le < self.text.len() && !line_blank_after(&self.text, le);
                if before {
                    new.insert(0, '\n');
                    base += 1;
                }
                if after {
                    new.push('\n');
                }
                let caret = (self.caret >= ls && self.caret <= le).then(|| {
                    let rel = self.caret - ls;
                    let to = map
                        .iter()
                        .rfind(|(o, _)| *o <= rel)
                        .map(|(_, n)| *n)
                        .unwrap_or(3);
                    base + to
                });
                self.maths_step(ls..le, &new, caret);
                true
            }
            LineKind::Maths(..) | LineKind::Other => false,
        }
    }

    /// Inline maths in a sentence (T7, E12, S8, P3): the selection on a prose
    /// line becomes `$…$`, or with no selection the maths that ends the
    /// sentence (`half of v is v/2 =`). One undo step; the caret goes after the
    /// maths, back in the sentence. False when there is nothing to wrap.
    pub fn inline_maths(&mut self) -> bool {
        let (range, caret_end) = if let Some(sel) = self.selection() {
            let s = &self.text[sel.clone()];
            if s.contains('\n') || s.contains('$') || s.trim().is_empty() {
                return false;
            }
            if line_kind(&self.text, sel.start) != LineKind::Prose {
                return false;
            }
            let lead = s.len() - s.trim_start().len();
            let trail = s.len() - s.trim_end().len();
            (sel.start + lead..sel.end - trail, true)
        } else {
            if line_kind(&self.text, self.caret) != LineKind::Prose {
                return false;
            }
            let (ls, le) = line_bounds(&self.text, self.caret);
            let Some(r) = sentence_tail(&self.text[ls..le]) else {
                return false;
            };
            (ls + r.start..ls + r.end, true)
        };
        let inner = self.text[range.clone()].to_string();
        let with = format!("${inner}$");
        let end = range.start + with.len();
        self.maths_step(range, &with, caret_end.then_some(end));
        true
    }

    /// After `=` typed at the end of a sentence that ends with maths: a
    /// one-time hint that Ctrl+M makes just that part maths. The sentence
    /// itself is left as it is.
    pub(super) fn tail_hint(&mut self) {
        let (ls, le) = line_bounds(&self.text, self.caret);
        if self.caret != le || line_kind(&self.text, ls) != LineKind::Prose {
            return;
        }
        if let Some(r) = sentence_tail(&self.text[ls..le]) {
            let tail = self.text[ls + r.start..ls + r.end].to_string();
            self.fire_hint(Hint::InlineMaths, &format!("Make \"{tail}\" maths? Ctrl+M"));
        }
    }

    /// Alt+= with no selection in the middle of a sentence: an empty inline
    /// maths `${}$` at the caret, with the caret in it. False when the caret's
    /// line is not a sentence (empty, or reads as maths: then the line becomes
    /// a maths line).
    pub fn empty_inline_maths(&mut self) -> bool {
        if self.selection().is_some() || line_kind(&self.text, self.caret) != LineKind::Prose {
            return false;
        }
        let (ls, le) = line_bounds(&self.text, self.caret);
        let known = defined_names(&self.text);
        if reads_as_maths(&self.text[ls..le], &known) {
            return false;
        }
        let at = self.caret;
        self.maths_step(at..at, "${}$", Some(at + 2));
        true
    }

    /// After a character typed into the empty inline maths that Alt+= made
    /// (`${x}$`), the placeholder braces go: `$x$`.
    pub fn settle_inline(&mut self) {
        let c = self.caret;
        let t = &self.text;
        if c < 3 || !t[c..].starts_with("}$") {
            return;
        }
        let Some(open) = t[..c].rfind("${") else {
            return;
        };
        let inner = &t[open + 2..c];
        if inner.chars().count() != 1 || inner.contains(['{', '}', '$']) {
            return;
        }
        let inner = inner.to_string();
        self.splice(open..c + 2, &format!("${inner}$"));
        self.caret = open + 1 + inner.len();
        self.fixup();
        self.revision += 1;
    }

    /// Makes the maths block at `at` prose again: its rows become lines of
    /// their own. False when `at` is not in a maths block.
    pub fn make_prose(&mut self, state: &mut MathsState, at: usize) -> bool {
        let LineKind::Maths(open, end) = line_kind(&self.text, at) else {
            return false;
        };
        let closed = self.text.get(end.saturating_sub(2)..end) == Some("$$") && end >= open + 4;
        let body_end = if closed { end - 2 } else { end };
        let raw = &self.text[open + 2..body_end];
        let lead = raw.len() - raw.trim_start().len();
        let rows: Vec<String> = raw
            .trim()
            .split("\\\\")
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
        let new = rows.join("\n\n");
        let caret = (self.caret >= open && self.caret <= end).then(|| {
            let rel = self.caret.saturating_sub(open + 2 + lead);
            open + rel.min(new.len())
        });
        let caret = caret.map(|c| {
            let mut c = c.min(open + new.len());
            while !new.is_char_boundary(c - open) {
                c -= 1;
            }
            c
        });
        if !rows.is_empty() {
            state.keep(rows[0].clone(), open);
        }
        self.maths_step(open..end, &new, caret);
        true
    }

    /// Ctrl+M or a click on the ∑ marker: flips the line at `at` between prose
    /// and maths. False when nothing changed.
    pub fn flip_maths(&mut self, state: &mut MathsState, at: usize) -> bool {
        if self.inline_maths() {
            return true;
        }
        match line_kind(&self.text, at) {
            // A line the page shows as prose although a `$$` before it is
            // unclosed (a blank line ends display maths): never unwrap a box
            // the caret is not on (E-N1).
            LineKind::Maths(open, _) if self.text[open..at].contains("\n\n") => false,
            LineKind::Maths(..) => self.make_prose(state, at),
            LineKind::Empty | LineKind::Prose => self.make_maths(at),
            LineKind::Other => false,
        }
    }

    /// After `]` typed in prose: `\[ … \]` on the line becomes a maths line
    /// `$$ … $$` (T5). Typed in the middle of a sentence, the maths gets a line
    /// of its own, as display maths does. One undo step. True when it did.
    pub fn bracket_display(&mut self) -> bool {
        let c = self.caret;
        if !self.text[..c].ends_with("\\]") || self.text[..c].ends_with("\\\\]") {
            return false;
        }
        let (ls, le) = line_bounds(&self.text, c);
        if in_fence(&self.text, ls) || display_marks(&self.text[..ls]).len() % 2 == 1 {
            return false;
        }
        // `\]` alone on the line under a maths block, typed to close it after
        // Enter had already left it: used up, as the block is closed.
        if self.text[ls..le].trim() == "\\]" && self.text[..ls].trim_end().ends_with("$$") {
            self.maths_step(ls..le, "", Some(ls));
            return true;
        }
        let Some(open) = self.text[ls..c - 2].rfind("\\[").map(|i| ls + i) else {
            return false;
        };
        let content = self.text[open + 2..c - 2].trim().to_string();
        if content.is_empty() || content.contains('$') {
            return false;
        }
        let before = self.text[ls..open].trim_end().to_string();
        let after = self.text[c..le].trim_start().to_string();
        let maths = format!("$$ {content} $$");
        let mut new = String::new();
        if !before.is_empty() {
            new.push_str(&before);
            new.push_str("\n\n");
        }
        new.push_str(&maths);
        let caret = ls + new.len();
        if !after.is_empty() {
            new.push_str("\n\n");
            new.push_str(&after);
        }
        self.maths_step(ls..le, &new, Some(caret));
        true
    }

    /// Enter at the end of a prose line that opens `\[` with no `\]` (T5): the
    /// line becomes a maths line. A lone `\[` becomes an empty maths line with
    /// the caret in it, and the Enter is used up (`Some(true)`); `\[ x = 1`
    /// becomes `$$ x = 1 $$` and Enter goes on to start a new line
    /// (`Some(false)`). None when the line does not open `\[`.
    pub fn bracket_enter(&mut self) -> Option<bool> {
        if self.selection().is_some() {
            return None;
        }
        let (ls, le) = line_bounds(&self.text, self.caret);
        let line = self.text[ls..le].trim();
        if self.caret != le
            || !line.starts_with("\\[")
            || line.contains("\\]")
            || line.contains('$')
            || in_fence(&self.text, ls)
            || display_marks(&self.text[..ls]).len() % 2 == 1
        {
            return None;
        }
        let content = line[2..].trim().to_string();
        if content.is_empty() {
            self.maths_step(ls..le, EMPTY_LINE, Some(ls + 3));
            return Some(true);
        }
        let maths = format!("$$ {content} $$");
        let end = ls + maths.len();
        self.maths_step(ls..le, &maths, Some(end));
        Some(false)
    }

    /// After a `}` typed in maths: when it finished a command whose boxes are
    /// all still empty (`\frac{}{}`, typed by someone used to LaTeX), the caret
    /// goes into its first box, where the next character is meant to go (T12).
    /// True when it moved.
    pub fn into_empty_command(&mut self) -> bool {
        let c = self.caret;
        if self.selection().is_some() || self.text[c..].starts_with('{') {
            return false;
        }
        let head = &self.text[..c];
        let mut rest = head;
        let mut groups = 0;
        while let Some(r) = rest.strip_suffix("{}") {
            rest = r;
            groups += 1;
        }
        if groups == 0 {
            return false;
        }
        let name = rest.len()
            - rest
                .trim_end_matches(|ch: char| ch.is_ascii_alphabetic())
                .len();
        let before = &rest[..rest.len() - name];
        let slashes = before.len() - before.trim_end_matches('\\').len();
        if name == 0 || slashes.is_multiple_of(2) {
            return false;
        }
        self.move_caret(rest.len() + 1, false);
        true
    }

    /// `]` typed in maths just after a `\` that is alone on a row of a display
    /// block (T-N1): `\]` closes the maths, as a typed `$$` does. The row goes
    /// (with the row break before it) and the caret goes just after the
    /// block's closing `$$`, so Enter starts a prose line. True when it did.
    pub fn bracket_close_row(&mut self) -> bool {
        let c = self.caret;
        if self.selection().is_some() || !self.text[..c].ends_with('\\') {
            return false;
        }
        let Some((open, close)) = display_around(&self.text, c).filter(|&(_, cl)| cl != usize::MAX)
        else {
            return false;
        };
        let (ls, _) = line_bounds(&self.text, c);
        if ls <= open || c > close || self.text[ls..c].trim() != "\\" {
            return false;
        }
        if !self.text[c..close].trim().is_empty() {
            return false;
        }
        // The row break that ends the row before: ` \\` and the newline.
        let head = self.text[..ls].trim_end();
        let Some(prev) = head.strip_suffix("\\\\") else {
            return false;
        };
        let keep = prev.trim_end().len();
        if keep <= open + 2 {
            return false;
        }
        self.maths_step(keep..close, " ", Some(keep + 3));
        true
    }

    /// True when the caret is at the end of a closed maths block: just after its
    /// closing `$$` at the end of the line, or after the last thing typed in it
    /// (only spaces before the closing `$$`). The caret is drawn at the end of
    /// the box in both places.
    pub fn at_maths_end(&self) -> bool {
        self.maths_end().is_some()
    }

    /// The offset just after the closing `$$` of the block the caret is at the
    /// end of (see [`Editor::at_maths_end`]).
    fn maths_end(&self) -> Option<usize> {
        if self.selection().is_some() {
            return None;
        }
        let c = self.caret;
        let (open, close) = display_around(&self.text, c.saturating_sub(1))
            .filter(|&(o, cl)| cl != usize::MAX && o < cl)?;
        let end = close + 2;
        let line_end = end == self.text.len() || self.text[end..].starts_with('\n');
        let inside = c > open + 1 && c <= close && self.text[c..close].trim().is_empty();
        (line_end && (c == end || inside)).then_some(end)
    }

    /// Backspace just after a maths line's closing `$$`, where the caret is
    /// drawn at the end of the box: it goes into the box and takes the last
    /// character there (S2), never the `$$` itself. False elsewhere.
    pub fn backspace_into_maths(&mut self) -> bool {
        let caret = self.caret;
        if !self.text[..caret].ends_with("$$") || self.maths_end() != Some(caret) {
            return false;
        }
        let inner = self.text[..caret - 2].trim_end_matches(' ').len();
        self.move_caret(inner, false);
        self.backspace_maths();
        true
    }

    /// Leaves the maths block the caret is at the end of, onto the empty line
    /// below it, written when there is none (one undo step). False when the
    /// caret is not at the end of a maths block.
    pub fn line_below_maths(&mut self) -> bool {
        let Some(end) = self.maths_end() else {
            return false;
        };
        self.text_line_below(end);
        true
    }

    /// Puts the caret on an empty text line right under the block ending at
    /// `end`, writing one (an undo step) when there is none to see there.
    fn text_line_below(&mut self, end: usize) {
        let rest = &self.text[end..];
        let newlines = rest.len() - rest.trim_start_matches('\n').len();
        let last = rest.trim().is_empty();
        // What parts an empty line from the blocks around it (page/blank.rs).
        let missing = match newlines {
            4.. => "",
            3 if !last => "\n",
            2.. if last => "",
            _ => "\n\n",
        };
        if missing.is_empty() {
            self.move_caret(end + 2, false);
        } else {
            self.maths_step(end..end, missing, Some(end + 2));
            self.last_kind = None;
        }
    }

    /// The closed `$$ … $$` block the caret is in (or just after): the offsets
    /// of its opening `$$` and just after its closing one.
    pub fn display_block(&self) -> Option<(usize, usize)> {
        display_around(&self.text, self.caret)
            .filter(|&(o, c)| c != usize::MAX && o < c)
            .map(|(o, c)| (o, c + 2))
    }

    /// Enter, Esc, or Down on the last row: out of the maths block (and of
    /// every template box in it) onto an empty text line under it. False when
    /// the caret is in no closed block.
    pub fn leave_block(&mut self) -> bool {
        if self.display_block().is_none() {
            return false;
        }
        self.leave_templates();
        let Some((_, end)) = self.display_block() else {
            return false;
        };
        self.text_line_below(end);
        true
    }

    /// Up on the first row of a block with no line above it, or Left at its
    /// start: onto an empty text line above it, written when there is none.
    /// False when the caret is in no closed block.
    pub fn leave_block_up(&mut self) -> bool {
        let Some((open, _)) = self.display_block() else {
            return false;
        };
        self.maths_step(open..open, "\n\n", Some(open));
        self.last_kind = None;
        true
    }

    /// A click beside or under the block holding the caret: onto the text
    /// line under it when there is one, else onto a new empty one.
    pub fn step_under_block(&mut self) -> bool {
        let Some((_, end)) = self.display_block() else {
            return false;
        };
        let rest = &self.text[end..];
        let gap = rest.len() - rest.trim_start_matches('\n').len();
        let next = &rest[gap..];
        if (2..4).contains(&gap) && !next.trim().is_empty() && !next.starts_with("$$") {
            self.move_caret(end + gap, false);
        } else {
            self.text_line_below(end);
        }
        true
    }

    /// Called before a character is typed. Inside a maths line, the closing
    /// `$$` that the editor wrote is stepped over when the person types it, and
    /// a `$` or space typed straight into an empty maths line is taken as part of
    /// opening it (someone typing `$$ ` by hand). A character typed just after
    /// the closing `$$` starts a new prose line under the block. True when the
    /// character is used up.
    pub fn maths_before_char(&mut self, ch: char) -> bool {
        if self.selection().is_some() {
            return false;
        }
        let caret = self.caret;
        // The second `$` of a `$$` typed by hand, after the first closed the line.
        if ch == '$' && self.closed_at.take() == Some((caret, self.revision)) {
            return true;
        }
        // Typing just after a maths line's closing `$$` goes on a new prose line
        // under it (a space there only starts the line).
        if self.text[..caret].ends_with("$$") && self.maths_end() == Some(caret) {
            self.line_below_maths();
            return ch == ' ';
        }
        if ch != '$' && ch != ' ' {
            return false;
        }
        let (ls, le) = line_bounds(&self.text, caret);
        let line = &self.text[ls..le];
        let lead = line.len() - line.trim_start().len();
        if line[lead..].starts_with("$$") {
            let inner = &line[lead + 2..];
            if let Some(body) = inner.trim_end().strip_suffix("$$") {
                if body.trim().is_empty() && caret == ls + lead + 3 {
                    return true;
                }
            }
        }
        if ch != '$' {
            return false;
        }
        // The block the caret is in (its rows may span several lines).
        let Some((open, close)) = display_around(&self.text, caret) else {
            return false;
        };
        if close == usize::MAX || caret <= open + 1 || caret > close + 1 {
            return false;
        }
        let rest = &self.text[caret..close + 2];
        let closing = rest.trim_start();
        // Only the closing braces of the boxes the caret is in before the
        // closing `$$` (`\frac{\pi}{6|} $$`): `$` leaves them all, and the maths (R2).
        let boxed = rest.trim_start_matches([' ', '}']) == "$$" && rest.contains('}');
        if boxed && caret > open + 2 {
            self.move_caret(close + 2, false);
            self.closed_at = Some((self.caret, self.revision));
            return true;
        }
        let first = closing == "$$" && caret > open + 2;
        let second = closing == "$" && caret == close + 1;
        if first || second {
            let gap = rest.len() - closing.len();
            // A space typed before the closing `$$` that already has one: keep one.
            let typed = self.text[..caret].len() - self.text[..caret].trim_end().len();
            let drop = if gap > 0 {
                typed.min(caret.saturating_sub(open + 3))
            } else {
                0
            };
            if drop > 0 {
                self.replace_inline(caret - drop..caret, "");
            }
            // A closing `$` steps over the whole closing `$$`: the maths is left.
            let to = self.caret + gap + if first { 2 } else { 1 };
            self.move_caret(to, false);
            if first {
                self.closed_at = Some((self.caret, self.revision));
            }
            return true;
        }
        false
    }

    /// Called after a character was typed in prose: `$`, `=` or `:=` typed on
    /// an empty line turns it into an empty maths line (an undo step of its own:
    /// the first Ctrl+Z gives back what was typed). True when it did.
    pub fn maths_after_char(&mut self, _state: &mut MathsState, ch: char) -> bool {
        if ch != '$' && ch != '=' {
            return false;
        }
        let (ls, le) = line_bounds(&self.text, self.caret);
        let typed = self.text[ls..le].trim();
        let start = match ch {
            '$' => typed == "$",
            _ => typed == "=" || typed == ":=",
        };
        if !start || in_fence(&self.text, ls) || display_marks(&self.text[..ls]).len() % 2 == 1 {
            return false;
        }
        let shown = typed.to_string();
        self.maths_step(ls..le, EMPTY_LINE, Some(ls + 3));
        self.fire_hint(
            Hint::StartMaths,
            &format!("Maths line. Ctrl+Z gives back the {shown}"),
        );
        true
    }

    /// Auto-detect, after a frame's input: when the caret has left the line it
    /// was on (Enter, an arrow key, a click) and that line is prose that reads as
    /// maths, it becomes a maths line. One undo step, so the first Ctrl+Z keeps
    /// it as text (and it is never turned into maths by itself again).
    pub fn maths_after_frame(
        &mut self,
        state: &mut MathsState,
        was: LineMark,
        enter: bool,
    ) -> bool {
        if state.auto_off || self.selection().is_some() {
            return false;
        }
        if self.revision != was.revision && !enter {
            return false;
        }
        if was.line_start > self.text.len() {
            return false;
        }
        let (ls, le) = line_bounds(&self.text, was.line_start);
        if ls != was.line_start || (self.caret >= ls && self.caret <= le) {
            return false;
        }
        if line_kind(&self.text, ls) != LineKind::Prose {
            return false;
        }
        let line = self.text[ls..le].trim().to_string();
        if state.is_kept(&line, ls) {
            return false;
        }
        // One line of its own (not part of a longer paragraph).
        if !line_blank_before(&self.text, ls) && ls > 0
            || le < self.text.len() && !line_blank_after(&self.text, le)
        {
            return false;
        }
        let known = defined_names(&self.text);
        if !reads_as_maths(&line, &known) {
            return false;
        }
        state.keep(line, ls);
        if !self.make_maths(ls) {
            return false;
        }
        self.typed_forms(ls);
        self.fire_hint(
            Hint::AutoMaths,
            "Turned into maths. Ctrl+Z keeps it as text.",
        );
        true
    }

    /// The maths line at `at`, just made from a prose line, gets what was
    /// typed converted as typing in maths converts it (`v**2/g` →
    /// `\frac{v^{2}}{g}`, P13, S16). Part of the same undo step, so the first
    /// Ctrl+Z gives back the line as typed.
    fn typed_forms(&mut self, at: usize) {
        let LineKind::Maths(open, end) = line_kind(&self.text, at) else {
            return;
        };
        let inner = &self.text[open..end];
        let (Some(body), true) = (inner.strip_prefix("$$ "), inner.ends_with(" $$")) else {
            return;
        };
        let body = &body[..body.len() - 3];
        if body.contains('$') || body.trim().is_empty() {
            return;
        }
        let new = super::convert::typed_in_maths(body);
        if new == body || new.is_empty() {
            return;
        }
        let range = open + 3..end - 3;
        let (old_len, caret) = (range.len(), self.caret);
        self.splice(range.clone(), &new);
        if caret >= range.end {
            self.caret = caret - old_len + new.len();
        } else if caret > range.start {
            self.caret = range.start + new.len();
        }
        self.fixup();
        self.revision += 1;
    }

    /// The caret's line, when it is a prose line of its own that ends in `=`
    /// (or `= ?`, `≈ ?`) and reads as maths: what auto-detect would turn into
    /// maths once the caret leaves it. `(start, end)` of the line.
    fn asking_line(&self, state: &MathsState) -> Option<(usize, usize)> {
        if state.auto_off || self.selection().is_some() {
            return None;
        }
        let (ls, le) = line_bounds(&self.text, self.caret);
        if line_kind(&self.text, ls) != LineKind::Prose {
            return None;
        }
        let line = self.text[ls..le].trim();
        let squeezed: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        let asks =
            (squeezed.ends_with('=') && !squeezed.ends_with("==") && !squeezed.ends_with(":="))
                || squeezed.ends_with("=?")
                || squeezed.ends_with("≈?");
        if !asks || state.is_kept(line, ls) {
            return None;
        }
        if !line_blank_before(&self.text, ls) || !line_blank_after(&self.text, le) {
            return None;
        }
        reads_as_maths(line, &defined_names(&self.text)).then_some((ls, le))
    }

    /// True when the caret's line would be turned into maths after a rest (see
    /// [`Editor::maths_after_rest`]).
    pub fn rest_candidate(&self, state: &MathsState) -> bool {
        self.asking_line(state).is_some()
    }

    /// The caret has rested on a prose line ending in `=` that reads as maths:
    /// the line is finished, so it becomes a maths line now (the caret stays at
    /// the same place in it). One undo step, like [`Editor::maths_after_frame`].
    pub fn maths_after_rest(&mut self, state: &mut MathsState) -> bool {
        let Some((ls, le)) = self.asking_line(state) else {
            return false;
        };
        state.keep(self.text[ls..le].trim().to_string(), ls);
        if !self.make_maths(ls) {
            return false;
        }
        self.typed_forms(ls);
        self.fire_hint(
            Hint::AutoMaths,
            "Turned into maths. Ctrl+Z keeps it as text.",
        );
        self.rested = Some(self.revision);
        true
    }

    /// Enter straight after a rest turned the caret's line into maths (nothing
    /// typed since): the same as Enter on that line had there been no rest, a
    /// new prose line under it (E-N1). True when it did.
    pub fn enter_after_rest(&mut self) -> bool {
        if self.rested.take() != Some(self.revision) || !self.at_maths_end() {
            return false;
        }
        self.line_below_maths()
    }

    /// Where the caret is now, for [`Editor::maths_after_frame`].
    pub fn line_mark(&self) -> LineMark {
        LineMark {
            line_start: line_bounds(&self.text, self.caret).0,
            revision: self.revision,
        }
    }
}

/// True when the line before the one starting at `ls` is blank (or there is none).
fn line_blank_before(text: &str, ls: usize) -> bool {
    if ls == 0 {
        return true;
    }
    let (ps, pe) = line_bounds(text, ls - 1);
    text[ps..pe].trim().is_empty()
}

/// True when the line after the one ending at `le` is blank (or there is none).
fn line_blank_after(text: &str, le: usize) -> bool {
    if le >= text.len() {
        return true;
    }
    let (ns, ne) = line_bounds(text, le + 1);
    text[ns..ne].trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ed(text: &str, caret: usize) -> Editor {
        let mut e = Editor::new(text);
        e.move_caret(caret, false);
        e
    }

    #[test]
    fn ctrl_m_flips_a_line_and_undo_flips_it_back() {
        let mut e = ed("Intro\n\nx := 5\n\nEnd", 9);
        assert!(e.flip_maths(&mut MathsState::default(), e.caret()));
        assert_eq!(e.text(), "Intro\n\n$$ x := 5 $$\n\nEnd");
        assert_eq!(e.caret(), 12, "the caret keeps its place in the line");
        assert!(e.flip_maths(&mut MathsState::default(), e.caret()));
        assert_eq!(e.text(), "Intro\n\nx := 5\n\nEnd");
        assert!(e.undo());
        assert_eq!(e.text(), "Intro\n\n$$ x := 5 $$\n\nEnd");
        assert!(e.undo());
        assert_eq!(e.text(), "Intro\n\nx := 5\n\nEnd");
    }

    #[test]
    fn an_empty_line_becomes_an_empty_maths_line() {
        let mut e = ed("Intro\n\n", 7);
        assert!(e.flip_maths(&mut MathsState::default(), 7));
        assert_eq!(e.text(), "Intro\n\n$$  $$");
        assert_eq!(e.caret(), 10);
    }

    #[test]
    fn headings_and_lists_are_not_flipped() {
        let mut e = ed("# Title\n\n- item", 3);
        assert!(!e.flip_maths(&mut MathsState::default(), 3));
        assert!(!e.flip_maths(&mut MathsState::default(), 12));
    }

    #[test]
    fn a_line_inside_a_paragraph_is_parted_from_it() {
        let mut e = ed("one two\nx + 1\nthree four", 9);
        assert!(e.flip_maths(&mut MathsState::default(), 9));
        assert_eq!(e.text(), "one two\n\n$$ x + 1 $$\n\nthree four");
    }

    #[test]
    fn inline_dollars_are_dropped_when_a_line_becomes_maths() {
        let mut e = ed("$x$ + 1", 0);
        assert!(e.flip_maths(&mut MathsState::default(), 0));
        assert_eq!(e.text(), "$$ x + 1 $$");
    }

    #[test]
    fn ctrl_m_on_a_sentence_never_unwraps_a_box_above_it() {
        let src = "$$ a = 1 \\\\\n\nSome words $$";
        let mut e = ed(src, 16);
        assert!(!e.flip_maths(&mut MathsState::default(), 16));
        assert_eq!(e.text(), src);
    }

    #[test]
    fn rows_become_lines_of_their_own() {
        let mut e = ed("$$ a = 1 \\\\\nb = 2 $$", 4);
        assert!(e.flip_maths(&mut MathsState::default(), 4));
        assert_eq!(e.text(), "a = 1\n\nb = 2");
    }

    #[test]
    fn dollar_on_an_empty_line_starts_maths_and_the_closing_is_stepped_over() {
        let mut st = MathsState::default();
        let mut e = ed("", 0);
        for ch in "$$ E = ? $$".chars() {
            if e.maths_before_char(ch) {
                continue;
            }
            e.insert_text(&ch.to_string());
            e.maths_after_char(&mut st, ch);
        }
        assert_eq!(e.text(), "$$ E = ? $$");
        assert_eq!(e.caret(), e.text().len());
    }

    #[test]
    fn equals_on_an_empty_line_starts_maths_and_undo_gives_it_back() {
        let mut st = MathsState::default();
        let mut e = ed("Intro\n\n", 7);
        e.insert_text("=");
        assert!(e.maths_after_char(&mut st, '='));
        assert_eq!(e.text(), "Intro\n\n$$  $$");
        assert!(e.hint().is_some());
        assert!(e.undo());
        assert_eq!(e.text(), "Intro\n\n=");
    }

    #[test]
    fn what_reads_as_maths() {
        let known = vec!["speed".to_string()];
        for yes in [
            "x := 5",
            "E = 2x + 5",
            "1.32 + 5 =",
            "sin(x)^2",
            "E := 2x + 5",
            "speed := 3",
            "speed * 2",
            "a + b = ?",
            "\\frac{1}{2} + 3",
            // Units after a number, and conversions (E11).
            "R = 3530 cm",
            "v = 7200 cm/s",
            "v in km/h =",
            "v to km/h =",
        ] {
            assert!(reads_as_maths(yes, &known), "{yes}");
        }
        for no in [
            "Hello world",
            "The answer is x := 5",
            "2024",
            "x",
            "x-ray",
            "Hi :)",
            "costs $5 = cheap",
            "e.g.",
            "I think so",
            "Values in mm",
            "the speed in km/h is high",
        ] {
            assert!(!reads_as_maths(no, &known), "{no}");
        }
    }

    #[test]
    fn auto_detect_turns_a_finished_line_into_maths_once() {
        let mut st = MathsState::default();
        let mut e = ed("# T\n\nx := 5", 11);
        let was = e.line_mark();
        e.enter(false, false);
        assert!(e.maths_after_frame(&mut st, was, true));
        assert_eq!(e.text(), "# T\n\n$$ x := 5 $$\n\n");
        assert_eq!(e.caret(), e.text().len(), "the caret stays on the new line");
        assert!(e.hint().is_some_and(|h| h.contains("Ctrl+Z")));
        // The first Ctrl+Z undoes only the detection, not the Enter.
        assert!(e.undo());
        assert_eq!(e.text(), "# T\n\nx := 5\n\n");
        // Leaving the line again does not turn it into maths a second time.
        e.move_caret(8, false);
        let was = e.line_mark();
        e.move_caret(e.text().len(), false);
        assert!(!e.maths_after_frame(&mut st, was, false));
    }

    /// E-F3: the same text asked again on a new line (here under a `%digits`
    /// line) is a new line: auto-detect turns it too.
    #[test]
    fn the_same_line_typed_again_lower_down_is_turned_too() {
        let mut st = MathsState::default();
        let mut e = ed("R =", 3);
        let was = e.line_mark();
        e.enter(false, false);
        assert!(e.maths_after_frame(&mut st, was, true));
        e.insert_text("%digits 4");
        let was = e.line_mark();
        e.enter(false, false);
        assert!(!e.maths_after_frame(&mut st, was, true));
        e.insert_text("R =");
        let was = e.line_mark();
        e.enter(false, false);
        assert!(e.maths_after_frame(&mut st, was, true), "{:?}", e.text());
        assert_eq!(e.text(), "$$ R = $$\n\n%digits 4\n\n$$ R = $$\n\n");
    }

    #[test]
    fn prose_lines_stay_prose() {
        let mut st = MathsState::default();
        let mut e = ed("Some words here", 15);
        let was = e.line_mark();
        e.enter(false, false);
        assert!(!e.maths_after_frame(&mut st, was, true));
        let mut off = MathsState {
            auto_off: true,
            ..MathsState::default()
        };
        let mut e = ed("x := 5", 6);
        let was = e.line_mark();
        e.enter(false, false);
        assert!(!e.maths_after_frame(&mut off, was, true));
    }

    #[test]
    fn names_defined_in_the_text() {
        let n = defined_names("speed := 3\n\nf(x) := x^2\n\ng \\equiv 9.81");
        assert_eq!(n, vec!["speed".to_string()]);
    }
}
