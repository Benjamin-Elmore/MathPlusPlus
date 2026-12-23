//! EDITFLOW F2: maths blocks are grey boxes, what the IDE shows by itself is
//! blue down to its `=`, and every block can be removed with the × at its
//! corner or with Backspace once it is empty.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use mpp_ide::page::{mode, remove, BlockTag, Page};
use mpp_ide::theme::{Mode, ThemeChoice};
use mpp_render::{Color, Primitive};

use super::runner::{app_with, click_at, harness, press, run, snapshot, text_of, Step, H};

/// `text` open with the caret at `at`.
fn open(text: &str, at: usize) -> H {
    let mut app = app_with(text);
    app.doc_mut().expect("doc").editor.move_caret(at, false);
    let mut h = harness(app);
    h.run_steps(3);
    h
}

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

fn caret(h: &H) -> usize {
    h.state().doc().unwrap().editor.caret()
}

/// The × of every block, on screen.
fn crosses(h: &H) -> Vec<Rect> {
    let off = h.state().diag.origin.to_vec2();
    remove::buttons(page(h), h.state().size)
        .map(|b| b.rect.translate(off))
        .collect()
}

fn boxes(h: &H) -> usize {
    mode::bands(page(h), h.state().size).len()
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
fn an_arrow_in_place_of_the_typed_equals_sign_is_blue() {
    let src = "$$ f(x) := x^2 $$\n\n$$ \\operatorname{linearisation}_{x=3} f = ? $$";
    let h = answered(src, 4, ThemeChoice::Light);
    let s = signs(&h, 1);
    let blue = Mode::Light.theme().result;
    assert_eq!(colours(&s, '→'), [blue], "{s:?}");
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

// ---- E6: the × and Backspace -------------------------------------------------------

const THREE: &str = "One.\n\n$$ a = 1 $$\n\n$$ b = 2 $$\n\n$$ c = 3 $$\n\nTwo.";

#[test]
fn every_block_in_a_shared_box_has_its_own_cross() {
    let h = open(THREE, 2);
    assert_eq!(boxes(&h), 1, "the three share a box");
    let xs = crosses(&h);
    assert_eq!(xs.len(), 3);
    for w in xs.windows(2) {
        assert!(!w[0].intersects(w[1]), "{w:?}");
    }
}

#[test]
fn the_cross_removes_only_its_block_and_ctrl_z_brings_it_back() {
    let mut h = open(THREE, 2);
    let x = crosses(&h)[1].center();
    click_at(&mut h, x);
    let want = "One.\n\n$$ a = 1 $$\n\n$$ c = 3 $$\n\nTwo.";
    assert_eq!(text_of(&h), want);
    assert_eq!(caret(&h), 2, "the caret stays where it was");
    assert_eq!(boxes(&h), 1);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(text_of(&h), THREE, "one undo step");
    press(&mut h, Modifiers::COMMAND, Key::Y);
    assert_eq!(text_of(&h), want);
}

#[test]
fn the_cross_removes_the_block_holding_the_caret() {
    let at = THREE.find("b = 2").unwrap() + 2;
    let mut h = open(THREE, at);
    let x = crosses(&h)[1].center();
    click_at(&mut h, x);
    assert_eq!(text_of(&h), "One.\n\n$$ a = 1 $$\n\n$$ c = 3 $$\n\nTwo.");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!((text_of(&h).as_str(), caret(&h)), (THREE, at));
}

#[test]
fn the_cross_on_the_only_block_leaves_an_empty_page_to_type_on() {
    let mut h = open("$$ x = 1 $$", 5);
    let x = crosses(&h)[0].center();
    click_at(&mut h, x);
    assert_eq!(text_of(&h), "");
    super::runner::type_text(&mut h, "hi");
    assert_eq!(text_of(&h), "hi");
}

fn button(h: &mut H, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

#[test]
fn a_press_on_the_cross_let_go_elsewhere_does_nothing() {
    let mut h = open(THREE, 2);
    let x = crosses(&h)[1].center();
    h.event(Event::PointerMoved(x));
    button(&mut h, x, true);
    let away = x + egui::vec2(-200.0, 0.0);
    for p in [x + egui::vec2(-60.0, 2.0), away] {
        h.event(Event::PointerMoved(p));
        h.step();
    }
    button(&mut h, away, false);
    h.run_steps(2);
    assert_eq!(text_of(&h), THREE);
    let doc = h.state().doc().unwrap();
    assert_eq!(doc.editor.caret(), 2, "the caret did not move");
    assert_eq!(doc.editor.selection(), None, "nothing was selected");
}

#[test]
fn a_screen_reader_can_press_the_cross() {
    let mut h = open(THREE, 2);
    let found: Vec<_> = h.query_all_by_label(remove::LABEL).collect();
    assert_eq!(found.len(), 3);
    assert_eq!(
        found[2].accesskit_node().role(),
        egui::accesskit::Role::Button
    );
    found[2].click_accesskit();
    drop(found);
    h.run_steps(3);
    assert_eq!(text_of(&h), "One.\n\n$$ a = 1 $$\n\n$$ b = 2 $$\n\nTwo.");
}

#[test]
fn backspace_in_an_empty_block_removes_it() {
    let src = "One.\n\n$$  $$\n\nTwo.";
    let mut h = open(src, 9);
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert_eq!(text_of(&h), "One.\n\nTwo.");
    assert_eq!(caret(&h), 4, "at the end of the text before it");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(text_of(&h), src);
    // Emptied by hand: the last character goes first, then the block.
    let mut h = open("$$ x $$", 4);
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert!(text_of(&h).starts_with("$$"), "{}", text_of(&h));
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert_eq!(text_of(&h), "");
}

#[test]
fn ctrl_m_turns_a_maths_line_back_into_text() {
    let mut h = open(THREE, THREE.find("b = 2").unwrap());
    press(&mut h, Modifiers::COMMAND, Key::M);
    assert_eq!(
        text_of(&h),
        "One.\n\n$$ a = 1 $$\n\nb = 2\n\n$$ c = 3 $$\n\nTwo."
    );
    assert!(!page(&h).in_math(caret(&h)));
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(text_of(&h), THREE);
}

// ---- Pictures ----------------------------------------------------------------------

#[test]
fn blocks_look_right_in_light_and_dark() {
    let src =
        format!("Some words with $x + 1$ in them.\n\n{ANSWERS}\n\nWords after.\n\n$$ y := 3 $$");
    for (choice, name) in [
        (ThemeChoice::Light, "replay_blocks_light"),
        (ThemeChoice::Dark, "replay_blocks_dark"),
    ] {
        let mut h = answered(&src, src.find("2 + 5").unwrap(), choice);
        // The pointer over the block above the caret's: both show their ×.
        let x = crosses(&h)[0];
        h.event(Event::PointerMoved(x.center()));
        h.run_steps(2);
        snapshot(&mut h, name);
    }
}

/// Preview has no ×: a click where one would be removes nothing.
#[test]
fn preview_has_no_cross() {
    let src = "$$ x := 1 $$\n\nWords.";
    let mut h = open(src, 5);
    let at = crosses(&h)[0].center();
    h.state_mut()
        .set_view_mode(mpp_ide::page::view_mode::ViewMode::Preview);
    h.run_steps(2);
    assert!(
        h.query_all_by_label(remove::LABEL).next().is_none(),
        "a screen reader is not offered it either"
    );
    click_at(&mut h, at);
    assert!(text_of(&h).contains("$$ x := 1 $$"), "{:?}", text_of(&h));
}
