//! EDITFLOW E9: Edit and Preview. Edit shows the boxes, ∑ markers and heading
//! labels; Preview is the clean page, and still takes typing.

use egui::epaint::{Color32, Shape};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mpp_ide::page::{mode, view_mode, ViewMode};
use mpp_ide::theme::{c32, ThemeChoice};
use mpp_ide::IdeApp;

use super::runner::{
    app_with, click_at, fresh, harness, press, run, snapshot, text_of, type_text, Seen, Step,
    Watch, H,
};

const PAGE: &str =
    "# Speed\n\nLet $v$ be the speed.\n\n## How far\n\n$$ d := 12 $$\n\nThe end.\n\n### Notes\n\nDone";

fn open(text: &str) -> H {
    let mut h = harness(app_with(text));
    h.run_steps(3);
    h
}

fn view(h: &H) -> ViewMode {
    h.state().view_mode
}

/// How many shapes of the last frame use `color` (fills, outlines and glyphs).
fn painted(h: &H, color: Color32) -> usize {
    fn count(s: &Shape, color: Color32) -> usize {
        match s {
            Shape::Vec(v) => v.iter().map(|s| count(s, color)).sum(),
            Shape::Rect(r) => usize::from(r.fill == color || r.stroke.color == color),
            Shape::Mesh(m) => usize::from(m.vertices.iter().any(|v| v.color == color)),
            Shape::Path(p) => usize::from(p.fill == color),
            _ => 0,
        }
    }
    h.output()
        .shapes
        .iter()
        .map(|s| count(&s.shape, color))
        .sum()
}

/// The editing aids on screen: maths tint, box outlines and ∑ markers.
fn aids(h: &H) -> [usize; 3] {
    let pal = h.state().mode.palette();
    [pal.maths_tint, pal.maths_outline, pal.maths_marker].map(|c| painted(h, c32(c)))
}

#[test]
fn ctrl_e_the_switch_and_the_menu_change_the_mode() {
    let mut h = open(PAGE);
    assert_eq!(view(&h), ViewMode::Edit, "Edit to start with");
    press(&mut h, Modifiers::COMMAND, Key::E);
    assert_eq!(view(&h), ViewMode::Preview);
    press(&mut h, Modifiers::COMMAND, Key::E);
    assert_eq!(view(&h), ViewMode::Edit);
    // Ctrl+Shift+E is the explorer's.
    press(&mut h, Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::E);
    assert_eq!(view(&h), ViewMode::Edit);
    // The switch, in the window's top-right corner.
    let r = h.get_by_label("Preview").rect();
    assert!(
        r.top() < 40.0 && r.right() > super::runner::SIZE.x - 40.0,
        "{r:?}"
    );
    click_at(&mut h, r.center());
    assert_eq!(view(&h), ViewMode::Preview);
    type_text(&mut h, "!");
    assert_eq!(text_of(&h), format!("{PAGE}!"), "the page has the keyboard");
    let r = h.get_by_label("Editing").rect();
    click_at(&mut h, r.center());
    assert_eq!(view(&h), ViewMode::Edit);
    // View → Preview.
    let r = h.get_by_label("View").rect();
    click_at(&mut h, r.center());
    h.run_steps(2);
    let items: Vec<_> = h
        .query_all_by_label_contains("Preview")
        .map(|n| n.rect())
        .filter(|r| r.top() > 40.0)
        .collect();
    assert_eq!(items.len(), 1, "one entry in the View menu");
    click_at(&mut h, items[0].center());
    assert_eq!(view(&h), ViewMode::Preview);
}

#[test]
fn preview_draws_no_boxes_markers_or_labels() {
    let mut app = app_with(PAGE);
    // Its ∑ button has the colour of the page's markers.
    app.show_toolbar = false;
    let mut h = harness(app);
    h.run_steps(3);
    assert!(aids(&h).iter().all(|&n| n > 0), "Edit: {:?}", aids(&h));
    let caret = h.state().doc().unwrap().caret_screen;
    let tops = Seen::of(&h).tops;
    press(&mut h, Modifiers::COMMAND, Key::E);
    h.run_steps(2);
    assert_eq!(aids(&h), [0, 0, 0], "Preview");
    // Switching moves nothing.
    assert_eq!(h.state().doc().unwrap().caret_screen, caret);
    assert_eq!(Seen::of(&h).tops, tops);
}

#[test]
fn headings_are_labelled_in_the_margin() {
    let h = open(PAGE);
    let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
    let labels = view_mode::heading_labels(&pc.page, &pc.doc, h.state().size, 0.0, 9999.0);
    let names: Vec<&str> = labels.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(names, ["H1", "H2", "H3"]);
    let origin = h.state().diag.origin;
    for l in &labels {
        assert!(l.rect.right() < 0.0, "in the margin: {l:?}");
        assert!(origin.x + l.rect.left() > 0.0, "on screen: {l:?}");
        assert!(pc
            .page
            .blocks
            .iter()
            .any(|b| { b.top <= l.rect.top() && l.rect.bottom() <= b.top + b.height }));
    }
}

/// Typing is the same in both modes, frame by frame.
#[test]
fn preview_takes_typing_like_edit() {
    let steps = [
        Step::Type("Some words to start"),
        Step::Key(Key::Enter),
        Step::Type("a := 4"),
        Step::Key(Key::Enter),
        Step::Type("a + 1 ="),
        Step::Pause,
    ];
    let mut texts = vec![];
    for view in [ViewMode::Edit, ViewMode::Preview] {
        let mut h = fresh();
        h.state_mut().view_mode = view;
        let mut watch = Watch::at_end();
        run(&mut h, &steps, |st, k, s| watch.frame(st, k, s));
        assert_eq!(h.state().view_mode, view);
        texts.push((text_of(&h), Seen::of(&h).answers));
    }
    assert!(texts[0].0.contains("$$ a := 4 $$"), "{}", texts[0].0);
    assert_eq!(texts[0], texts[1]);
}

/// With no marker drawn, a click where it would be is only a click.
#[test]
fn a_click_in_the_margin_flips_nothing_in_preview() {
    let mut h = open(PAGE);
    press(&mut h, Modifiers::COMMAND, Key::E);
    let st = h.state();
    let pc = st.doc().unwrap().page_cache().unwrap().clone();
    let at = mode::bands(&pc.page, st.size)[0].marker.center() + st.diag.origin.to_vec2();
    click_at(&mut h, at);
    assert!(text_of(&h).contains("$$ d := 12 $$"));
    assert!(h.query_by_label(mpp_ide::access::MARKER_LABEL).is_none());
}

#[test]
fn the_mode_is_remembered() {
    let dir = std::env::temp_dir().join(format!("mpp-modes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut app = IdeApp::empty();
    app.restore_session(&dir, None);
    assert_eq!(app.view_mode, ViewMode::Edit);
    app.set_view_mode(ViewMode::Preview);
    app.persist_settings();
    let mut again = IdeApp::empty();
    again.restore_session(&dir, None);
    assert_eq!(again.view_mode, ViewMode::Preview);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn edit_and_preview_look_right() {
    for (choice, theme) in [(ThemeChoice::Light, "light"), (ThemeChoice::Dark, "dark")] {
        for view in [ViewMode::Edit, ViewMode::Preview] {
            let mut app = app_with(PAGE);
            app.set_theme_choice(choice);
            app.view_mode = view;
            let mut h = harness(app);
            h.run_steps(3);
            run(&mut h, &[Step::Pause], |_, _, _| {});
            let name = view.label().to_lowercase();
            snapshot(&mut h, &format!("mode_{name}_{theme}"));
        }
    }
}
