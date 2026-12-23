//! EDITFLOW F2: maths blocks are grey boxes, what the IDE shows by itself is
//! blue down to its `=`, and every block can be removed with the × at its
//! corner or with Backspace once it is empty.

use egui::{Key, Modifiers};
use mpp_ide::page::{BlockTag, Page};
use mpp_ide::theme::{Mode, ThemeChoice};
use mpp_render::{Color, Primitive};

use super::runner::{app_with, harness, press, run, text_of, Step, H};

/// `text` open with the caret at `at`, once every answer is on the page.
fn answered(text: &str, at: usize, choice: ThemeChoice) -> H {
    let mut app = app_with(text);
    app.doc_mut().expect("doc").editor.move_caret(at, false);
    app.set_theme_choice(choice);
    let mut h = harness(app);
    h.run_steps(3);
    run(&mut h, &[Step::Pause], |_, _, _| {});
    h
}

fn page(h: &H) -> &Page {
    &h.state().doc().unwrap().page_cache().unwrap().page
}

/// Every sign drawn in the maths block `n` with its colour.
fn signs(h: &H, n: usize) -> Vec<(char, Color)> {
    page(h)
        .blocks
        .iter()
        .filter(|b| b.tag == BlockTag::Math)
        .nth(n)
        .expect("a maths block")
        .dl
        .items
        .iter()
        .filter_map(|p| match p {
            Primitive::Glyph { ch, color, .. } => Some((*ch, *color)),
            // A ✓ or ✗ drawn as strokes.
            Primitive::Path { color, .. } => Some(('/', *color)),
            _ => None,
        })
        .collect()
}

fn colours(signs: &[(char, Color)], ch: char) -> Vec<Color> {
    signs.iter().filter(|s| s.0 == ch).map(|s| s.1).collect()
}

// ---- E5: grey boxes ----------------------------------------------------------------

#[test]
fn a_maths_box_is_a_neutral_grey() {
    for mode in [Mode::Light, Mode::Dark] {
        let pal = mode.palette();
        let (t, page) = (pal.maths_tint, pal.theme.background);
        let spread = t.r.max(t.g).max(t.b) - t.r.min(t.g).min(t.b);
        assert!(spread <= 2, "{mode:?}: {t:?} is tinted");
        let step = (i32::from(t.g) - i32::from(page.g)).abs();
        assert!(step >= 12, "{mode:?}: the box is lost on the page ({step})");
    }
}

// ---- E5b: shown answers are blue ---------------------------------------------------

const ANSWERS: &str = "$$ 1 + 3 $$\n\n$$ 2 + 4 = $$\n\n$$ 2 + 5 = ? $$\n\n$$ 1/3 \\approx ? $$\n\n\
    $$ a := 4 $$\n\n$$ E := 2a + 1 $$\n\n$$ E = 9 $$\n\n$$ E = 8 $$";

#[test]
fn an_answer_the_ide_shows_is_blue_with_its_equals_sign() {
    for (choice, mode) in [
        (ThemeChoice::Light, Mode::Light),
        (ThemeChoice::Dark, Mode::Dark),
    ] {
        let h = answered(ANSWERS, 4, choice);
        let t = mode.theme();
        let (ink, blue) = (t.text, t.result);
        assert!(blue.b > blue.r && blue.b > blue.g, "{blue:?} is no blue");
        // An answer nobody asked for: its `=` is not in the file.
        let s = signs(&h, 0);
        assert_eq!(colours(&s, '1'), [ink], "{s:?}");
        assert_eq!(colours(&s, '='), [blue], "{s:?}");
        assert_eq!(colours(&s, '4'), [blue], "{s:?}");
        // A typed `=` is ink, its answer blue.
        for (n, answer) in [(1, '6'), (2, '7')] {
            let s = signs(&h, n);
            assert_eq!(colours(&s, '='), [ink], "{s:?}");
            assert_eq!(colours(&s, answer), [blue], "{s:?}");
        }
        let s = signs(&h, 3);
        assert_eq!(colours(&s, '≈'), [ink], "typed: {s:?}");
        assert!(colours(&s, '3').contains(&blue), "{s:?}");
        // A definition's value.
        let s = signs(&h, 5);
        assert_eq!(colours(&s, '≔'), [ink], "{s:?}");
        assert_eq!(colours(&s, '='), [blue], "{s:?}");
        assert_eq!(colours(&s, '9'), [blue], "{s:?}");
        // Checks keep the colours that say whether they hold.
        let s = signs(&h, 6);
        assert_eq!(colours(&s, '='), [ink], "{s:?}");
        let last = s.last().expect("the check's mark").1;
        assert!(last.g > last.b && last.g > last.r, "{s:?}");
        let s = signs(&h, 7);
        assert_eq!(colours(&s, '='), [ink, t.error], "{s:?}");
    }
}

#[test]
fn a_kept_answer_is_typed_text() {
    let mut h = answered("$$ 1 + 3 $$", 4, ThemeChoice::Light);
    press(&mut h, Modifiers::COMMAND, Key::Enter);
    let kept = text_of(&h);
    assert_ne!(kept, "$$ 1 + 3 $$", "Ctrl+Enter writes the answer down");
    run(&mut h, &[Step::Pause], |_, _, _| {});
    let ink = Mode::Light.theme().text;
    let s = signs(&h, 0);
    assert_eq!(colours(&s, '=')[0], ink, "{kept}: {s:?}");
}
